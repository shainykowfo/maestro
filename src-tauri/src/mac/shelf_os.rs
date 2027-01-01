//! macOS shelf helpers: files and text on the clipboard, dragging a file out.
use super::on_main;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_foundation::NSString;
use raw_window_handle::{AppKitWindowHandle, HandleError, HasWindowHandle, RawWindowHandle, WindowHandle};
use std::path::{Path, PathBuf};
use std::ptr::NonNull;

pub fn file_icon_data_url(_path: &str) -> Option<String> {
    None
}

/// The files themselves, so that Finder and chats can paste them.
pub fn copy_files(paths: &[String], lang: &str) -> Result<(), String> {
    let paths = paths.to_vec();
    let ok = on_main(move || unsafe {
        let board: Retained<AnyObject> = msg_send![class!(NSPasteboard), generalPasteboard];
        let list: Retained<AnyObject> = msg_send![class!(NSMutableArray), array];
        for p in &paths {
            let url: Retained<AnyObject> = msg_send![class!(NSURL), fileURLWithPath: &*NSString::from_str(p)];
            let _: () = msg_send![&*list, addObject: &*url];
        }
        let _: isize = msg_send![&*board, clearContents];
        let ok: bool = msg_send![&*board, writeObjects: &*list];
        ok
    });
    ok.then_some(()).ok_or_else(|| crate::tr(lang, "Не удалось скопировать файл", "Could not copy the file").into())
}

pub fn copy_path(path: &str, _lang: &str) -> Result<(), String> {
    agents::desktop::copy(path).map_err(|e| e.to_string())
}

struct Island(NonNull<std::ffi::c_void>);

impl HasWindowHandle for Island {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // SAFETY: the view belongs to the island window, which lives as long as the program.
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::AppKit(AppKitWindowHandle::new(self.0))) })
    }
}

/// Main thread, while the mouse button is down.
pub fn drag_out(window: isize, path: &str, lang: &str) -> Result<(), String> {
    let fail = || crate::tr(lang, "Не удалось перетащить файл", "Could not drag the file").to_string();
    if !Path::new(path).exists() {
        return Err(crate::tr(lang, "Файла больше нет", "The file is gone").into());
    }
    let view: *mut AnyObject = unsafe { msg_send![window as *mut AnyObject, contentView] };
    let island = Island(NonNull::new(view.cast()).ok_or_else(fail)?);
    let icon = drag::Image::Raw(include_bytes!("../../icons/32x32.png").to_vec());
    drag::start_drag(&island, drag::DragItem::Files(vec![PathBuf::from(path)]), icon, |_, _| {}, drag::Options::default())
        .map_err(|e| {
            crate::log::log(&format!("drag out: {e}"));
            fail()
        })
}
