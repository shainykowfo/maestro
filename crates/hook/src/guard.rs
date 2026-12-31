//! Сторож показателя громкости и яркости Windows. Пока Maestro показывает уровни сам, окно показателя прозрачно.
//! Сторож ждёт конца Maestro и возвращает окно, даже если программу закрыли силой.

use windows_sys::core::w;
use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject, INFINITE, PROCESS_SYNCHRONIZE};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetPropW, GetWindowLongPtrW, RemovePropW, SetLayeredWindowAttributes, SetWindowLongPtrW, GWL_EXSTYLE,
    LWA_ALPHA, WS_EX_LAYERED,
};

pub fn wait_and_release(pid: u32) {
    // SAFETY: дескриптор проверяется и закрывается; окна чужие, но функции принимают и уже закрытые.
    unsafe {
        let maestro = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !maestro.is_null() {
            WaitForSingleObject(maestro, INFINITE);
            CloseHandle(maestro);
        }
        let mut h = std::ptr::null_mut();
        for _ in 0..50 {
            h = FindWindowExW(std::ptr::null_mut(), h, w!("XamlExplorerHostIslandWindow"), std::ptr::null());
            if h.is_null() {
                break;
            }
            // Окно мог уже занять новый Maestro: чужую метку не трогаем.
            if GetPropW(h, w!("Maestro.Veil")) as usize == pid as usize {
                SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA);
                SetWindowLongPtrW(h, GWL_EXSTYLE, GetWindowLongPtrW(h, GWL_EXSTYLE) & !(WS_EX_LAYERED as isize));
                RemovePropW(h, w!("Maestro.Veil"));
            }
        }
    }
}
