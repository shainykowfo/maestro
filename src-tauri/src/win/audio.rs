//! Per-process WASAPI loopback audio capture (`AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK`)
//! so spectrum bars react ONLY to the active media player, not calls or system dings.
//! Runs ONLY while `bands{on:true}` AND `playing == true` AND the island is visible.
use crate::audio_dsp::SpectrumAnalyzer;
use serde_json::{json, Value};
use std::mem::ManuallyDrop;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use windows::core::{implement, Interface, HRESULT, PCWSTR};
use windows::Win32::Media::Audio::{
    ActivateAudioInterfaceAsync, IActivateAudioInterfaceAsyncOperation,
    IActivateAudioInterfaceCompletionHandler, IActivateAudioInterfaceCompletionHandler_Impl,
    IAudioCaptureClient, IAudioClient, AUDIOCLIENT_ACTIVATION_PARAMS,
    AUDIOCLIENT_ACTIVATION_PARAMS_0, AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
    AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS, AUDCLNT_SHAREMODE_SHARED,
    AUDCLNT_STREAMFLAGS_EVENTCALLBACK, AUDCLNT_STREAMFLAGS_LOOPBACK,
    PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE, VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, WAVEFORMATEX, WAVE_FORMAT_PCM,
};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{
    CoInitializeEx, BLOB, COINIT_MULTITHREADED,
};
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject, INFINITE};
use windows::Win32::System::Variant::VT_BLOB;
use windows::Win32::Foundation::{CloseHandle, E_FAIL, HANDLE};

type BandsSink = Arc<dyn Fn(Value) + Send + Sync>;

static SINK: OnceLock<BandsSink> = OnceLock::new();
static WANTED: AtomicBool = AtomicBool::new(false);
static PLAYING: AtomicBool = AtomicBool::new(false);
static VISIBLE: AtomicBool = AtomicBool::new(true);
static TARGET_PID: AtomicU32 = AtomicU32::new(0);
static RUNNING: AtomicBool = AtomicBool::new(false);
/// Номер последнего захвата: старый поток, увидев новый номер, заканчивает.
static TURN: AtomicU32 = AtomicU32::new(0);

pub fn init(on_bands: impl Fn(Value) + Send + Sync + 'static) {
    let _ = SINK.set(Arc::new(on_bands));
}

pub fn set_wanted(on: bool) {
    WANTED.store(on, Ordering::SeqCst);
    reconcile();
}

pub fn set_playback(playing: bool, pid: Option<u32>) {
    PLAYING.store(playing, Ordering::SeqCst);
    TARGET_PID.store(pid.unwrap_or(0), Ordering::SeqCst);
    reconcile();
}

pub fn set_visible(visible: bool) {
    VISIBLE.store(visible, Ordering::SeqCst);
    reconcile();
}

fn should_run() -> bool {
    WANTED.load(Ordering::SeqCst)
        && PLAYING.load(Ordering::SeqCst)
        && VISIBLE.load(Ordering::SeqCst)
        && TARGET_PID.load(Ordering::SeqCst) != 0
}

fn reconcile() {
    if should_run() {
        if !RUNNING.swap(true, Ordering::SeqCst) {
            let turn = TURN.fetch_add(1, Ordering::SeqCst) + 1;
            std::thread::spawn(move || {
                let pid = TARGET_PID.load(Ordering::SeqCst);
                let heard = pid != 0 && unsafe { capture(pid, turn) }.is_ok();
                if TURN.load(Ordering::SeqCst) != turn {
                    return;
                }
                RUNNING.store(false, Ordering::SeqCst);
                // Источник сменился на ходу — слушаем новый. После ошибки сами не повторяем: ждём следующего события.
                if heard {
                    if let Some(sink) = SINK.get() {
                        sink(json!({ "type": "bands", "v": vec![0.0f32; 24] }));
                    }
                    reconcile();
                }
            });
        }
    }
}

/// Событие Windows; закрывается вместе с последним владельцем.
struct Event(HANDLE);
unsafe impl Send for Event {}
unsafe impl Sync for Event {}
impl Drop for Event {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct ActivationHandler {
    done: Arc<Event>,
}

impl IActivateAudioInterfaceCompletionHandler_Impl for ActivationHandler_Impl {
    fn ActivateCompleted(
        &self,
        _activateoperation: windows::core::Ref<'_, IActivateAudioInterfaceAsyncOperation>,
    ) -> windows::core::Result<()> {
        unsafe { SetEvent(self.done.0) }
    }
}

const RATE: u32 = 44_100;

/// Слушает звук одной программы, пока она играет и остров виден.
unsafe fn capture(pid: u32, turn: u32) -> windows::core::Result<()> {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let done = Arc::new(Event(CreateEventW(None, false, false, PCWSTR::null())?));
    let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: pid,
                ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
            },
        },
    };
    // PROPVARIANT при уничтожении освобождает свой blob, а он лежит на стеке: без ManuallyDrop портится куча.
    let mut pv = ManuallyDrop::new(PROPVARIANT::default());
    let raw = &mut *pv.Anonymous.Anonymous;
    raw.vt = VT_BLOB;
    raw.Anonymous.blob = BLOB {
        cbSize: std::mem::size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32,
        pBlobData: &mut params as *mut _ as *mut u8,
    };
    let handler: IActivateAudioInterfaceCompletionHandler = ActivationHandler { done: done.clone() }.into();
    let op = ActivateAudioInterfaceAsync(
        VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
        &IAudioClient::IID,
        Some(&*pv as *const PROPVARIANT),
        &handler,
    )?;
    // Параметры на стеке должны дожить до ответа.
    WaitForSingleObject(done.0, INFINITE);
    let mut hr = HRESULT(0);
    let mut iface = None;
    op.GetActivateResult(&mut hr, &mut iface)?;
    hr.ok()?;
    let client: IAudioClient = iface.ok_or(windows::core::Error::from(E_FAIL))?.cast()?;

    // Своего формата у такого захвата нет (GetMixFormat отвечает E_NOTIMPL): называем сами.
    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: 2,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * 4,
        nBlockAlign: 4,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    client.Initialize(
        AUDCLNT_SHAREMODE_SHARED,
        AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
        200_000,
        0,
        &format,
        None,
    )?;
    let ready = Event(CreateEventW(None, false, false, PCWSTR::null())?);
    client.SetEventHandle(ready.0)?;
    let capture: IAudioCaptureClient = client.GetService()?;
    client.Start()?;

    let mut analyzer = SpectrumAnalyzer::new();
    let mut mono = Vec::with_capacity(2048);
    let mut last_emit = Instant::now();
    while TURN.load(Ordering::SeqCst) == turn && should_run() && TARGET_PID.load(Ordering::SeqCst) == pid {
        WaitForSingleObject(ready.0, 200);
        while capture.GetNextPacketSize()? > 0 {
            let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0u32, 0u32);
            capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
            mono.clear();
            // AUDCLNT_BUFFERFLAGS_SILENT = 0x2
            if flags & 0x2 != 0 || data.is_null() {
                mono.resize(frames as usize, 0.0);
            } else {
                let s = std::slice::from_raw_parts(data as *const i16, frames as usize * 2);
                mono.extend(s.chunks_exact(2).map(|f| (f[0] as f32 + f[1] as f32) / 65536.0));
            }
            capture.ReleaseBuffer(frames)?;
            analyzer.push_samples(&mono);
        }
        if last_emit.elapsed() >= Duration::from_millis(33) {
            if let Some(sink) = SINK.get() {
                sink(json!({ "type": "bands", "v": analyzer.compute(RATE) }));
            }
            last_emit = Instant::now();
        }
    }
    let _ = client.Stop();
    Ok(())
}
