//! Event-driven Windows HUD notifications (volume, mute, mic, device, battery 20%/10%).
//! Uses COM callbacks (`IAudioEndpointVolumeCallback`, `IMMNotificationClient`) and
//! `WM_POWERBROADCAST` (`GUID_BATTERY_PERCENTAGE_REMAINING`). Zero polling. Volume and brightness levels: see `levels.rs`.
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use windows::core::{implement, PCWSTR};
use windows::Win32::Media::Audio::Endpoints::{
    IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl,
};
use windows::Win32::Media::Audio::{
    eCapture, eConsole, eRender, EDataFlow, ERole, IMMDeviceEnumerator, IMMNotificationClient,
    IMMNotificationClient_Impl, MMDeviceEnumerator, AUDIO_VOLUME_NOTIFICATION_DATA,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ,
};
use windows::Win32::System::Power::POWERBROADCAST_SETTING;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::PROPERTYKEY;

/// Standard Windows `GUID_BATTERY_PERCENTAGE_REMAINING` (`{A7AD8041-B45A-4CAE-87A3-EECBB468A9E1}`).
pub const GUID_BATTERY_PERCENTAGE_REMAINING: windows::core::GUID =
    windows::core::GUID::from_u128(0xa7ad8041_b45a_4cae_87a3_eecbb468a9e1);

type HudCallback = Arc<dyn Fn(Value) + Send + Sync>;

static HUD_CB: OnceLock<HudCallback> = OnceLock::new();
static STARTED: AtomicBool = AtomicBool::new(false);
static LAST_BATTERY: AtomicU32 = AtomicU32::new(101);
static WARNED_20: AtomicBool = AtomicBool::new(false);
static WARNED_10: AtomicBool = AtomicBool::new(false);

pub fn start(on_hud: impl Fn(Value) + Send + Sync + 'static) {
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    let _ = HUD_CB.set(Arc::new(on_hud));
    super::levels::start();

    std::thread::spawn(|| unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(enumerator): windows::core::Result<IMMDeviceEnumerator> =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return;
        };
        let (wake, woken) = std::sync::mpsc::channel();
        let client: IMMNotificationClient = DeviceNotifyClient { wake: Mutex::new(wake) }.into();
        let _ = enumerator.RegisterEndpointNotificationCallback(&client);
        let mut speaker = listen(&enumerator, false);
        let mut mic = listen(&enumerator, true);
        // Сменились наушники или микрофон — слушаем громкость нового устройства.
        while let Ok(is_mic) = woken.recv() {
            let slot = if is_mic { &mut mic } else { &mut speaker };
            if let Some((_, vol, cb)) = slot.take() {
                let _ = vol.UnregisterControlChangeNotify(&cb);
            }
            *slot = listen(&enumerator, is_mic);
            if let (false, Some((name, ..))) = (is_mic, &speaker) {
                emit(json!({ "type": "hud", "kind": "device", "value": 1.0, "text": name }));
            }
        }
    });
}

type Listening = (String, IAudioEndpointVolume, IAudioEndpointVolumeCallback);

unsafe fn listen(devices: &IMMDeviceEnumerator, is_mic: bool) -> Option<Listening> {
    if !is_mic {
        super::levels::volume(None, false);
    }
    let dev = devices.GetDefaultAudioEndpoint(if is_mic { eCapture } else { eRender }, eConsole).ok()?;
    let vol = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok()?;
    let now = (
        vol.GetMasterVolumeLevelScalar().unwrap_or(0.0),
        vol.GetMute().is_ok_and(|m| m.as_bool()),
    );
    if !is_mic {
        super::levels::volume(Some((now.0 as f64, now.1)), false);
    }
    let cb: IAudioEndpointVolumeCallback = EndpointVolumeCb { is_mic, last: Mutex::new(now) }.into();
    vol.RegisterControlChangeNotify(&cb).ok()?;
    let name = dev
        .OpenPropertyStore(STGM_READ)
        .and_then(|p| p.GetValue(&PKEY_Device_FriendlyName))
        .map(|v| v.to_string())
        .unwrap_or_default();
    Some((name, vol, cb))
}

pub(super) fn emit(v: Value) {
    if let Some(cb) = HUD_CB.get() {
        cb(v);
    }
}

pub fn on_power_broadcast(wparam: usize, lparam: isize) {
    // PBT_APMPOWERSTATUSCHANGE: зарядку подключили или отключили
    if wparam == 0x000A {
        super::levels::power_changed();
        return;
    }
    // PBT_POWERSETTINGCHANGE = 0x8013
    if wparam != 0x8013 || lparam == 0 {
        return;
    }
    unsafe {
        let pbs = &*(lparam as *const POWERBROADCAST_SETTING);
        if pbs.PowerSetting == GUID_BATTERY_PERCENTAGE_REMAINING && pbs.DataLength >= 4 {
            let pct = std::ptr::read_unaligned(pbs.Data.as_ptr() as *const u32);
            let prev = LAST_BATTERY.swap(pct, Ordering::SeqCst);
            if pct > 22 {
                WARNED_20.store(false, Ordering::SeqCst);
                WARNED_10.store(false, Ordering::SeqCst);
            } else if pct <= 10 && prev > 10 && !WARNED_10.swap(true, Ordering::SeqCst) {
                emit(json!({
                    "type": "hud",
                    "kind": "battery",
                    "value": (pct as f64) / 100.0
                }));
            } else if pct <= 20 && prev > 20 && !WARNED_20.swap(true, Ordering::SeqCst) {
                emit(json!({
                    "type": "hud",
                    "kind": "battery",
                    "value": (pct as f64) / 100.0
                }));
            }
        }
    }
}

#[implement(IAudioEndpointVolumeCallback)]
struct EndpointVolumeCb {
    is_mic: bool,
    last: Mutex<(f32, bool)>,
}

impl IAudioEndpointVolumeCallback_Impl for EndpointVolumeCb_Impl {
    fn OnNotify(&self, pnotify: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> windows::core::Result<()> {
        let Some(data) = (unsafe { pnotify.as_ref() }) else {
            return Ok(());
        };
        let (vol, muted) = (data.fMasterVolume.clamp(0.0, 1.0), data.bMuted.as_bool());
        let was = std::mem::replace(&mut *self.last.lock().unwrap(), (vol, muted));
        // Громкость микрофона программы звонков крутят сами: показываем только включение и выключение.
        if was == (vol, muted) || self.is_mic && was.1 == muted {
            return Ok(());
        }
        if !self.is_mic {
            super::levels::volume(Some((vol as f64, muted)), true);
            return Ok(());
        }
        emit(json!({ "type": "hud", "kind": "mic", "value": if muted { 0.0 } else { vol } }));
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct DeviceNotifyClient {
    wake: Mutex<std::sync::mpsc::Sender<bool>>,
}

impl IMMNotificationClient_Impl for DeviceNotifyClient_Impl {
    fn OnDeviceStateChanged(
        &self,
        _pwstrdeviceid: &PCWSTR,
        _dwnewstate: windows::Win32::Media::Audio::DEVICE_STATE,
    ) -> windows::core::Result<()> {
        Ok(())
    }

    fn OnDeviceAdded(&self, _pwstrdeviceid: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }

    fn OnDeviceRemoved(&self, _pwstrdeviceid: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }

    fn OnDefaultDeviceChanged(
        &self,
        flow: EDataFlow,
        role: ERole,
        _pwstrdefaultdeviceid: &PCWSTR,
    ) -> windows::core::Result<()> {
        // Внутри этого вызова менять подписки нельзя: просим свой поток.
        if role == eConsole {
            let _ = self.wake.lock().unwrap().send(flow == eCapture);
        }
        Ok(())
    }

    fn OnPropertyValueChanged(
        &self,
        _pwstrdeviceid: &PCWSTR,
        _key: &PROPERTYKEY,
    ) -> windows::core::Result<()> {
        Ok(())
    }
}
