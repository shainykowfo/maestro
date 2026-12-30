//! Windows shelf helpers: shell icon extraction, clipboard copy, and real OLE drag-out (`DoDragDrop`).
use base64::Engine;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use windows::core::PCWSTR;
use windows::Win32::Foundation::GlobalFree;
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS,
};
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::{CF_HDROP, CF_UNICODETEXT, DROPEFFECT_COPY, DROPEFFECT_LINK};
use windows::Win32::UI::Shell::{
    BHID_DataObject, IShellItem, SHCreateItemFromParsingName, SHDoDragDrop, SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON,
    SHGFI_LARGEICON,
};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

pub fn file_icon_data_url(path: &str) -> Option<String> {
    let wpath = wide(path);
    unsafe {
        let mut sfi = SHFILEINFOW::default();
        let ok = SHGetFileInfoW(
            PCWSTR(wpath.as_ptr()),
            Default::default(),
            Some(&mut sfi),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if ok == 0 || sfi.hIcon.is_invalid() {
            return None;
        }
        let mut info = ICONINFO::default();
        if GetIconInfo(sfi.hIcon, &mut info).is_err() {
            let _ = DestroyIcon(sfi.hIcon);
            return None;
        }
        let mut bm = BITMAP::default();
        GetObjectW(
            info.hbmColor.into(),
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bm as *mut _ as *mut _),
        );
        let (w, h) = (bm.bmWidth.max(1), bm.bmHeight.max(1));
        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut buf = vec![0u8; (w * h * 4) as usize];
        let dc = GetDC(None);
        let got = GetDIBits(
            dc,
            info.hbmColor,
            0,
            h as u32,
            Some(buf.as_mut_ptr() as *mut _),
            &mut bi,
            DIB_RGB_COLORS,
        );
        let _ = ReleaseDC(None, dc);
        if !info.hbmColor.is_invalid() {
            let _ = DeleteObject(info.hbmColor.into());
        }
        if !info.hbmMask.is_invalid() {
            let _ = DeleteObject(info.hbmMask.into());
        }
        let _ = DestroyIcon(sfi.hIcon);
        if got == 0 {
            return None;
        }
        let no_alpha = buf.chunks(4).all(|p| p[3] == 0);
        for p in buf.chunks_mut(4) {
            p.swap(0, 2);
            if no_alpha {
                p[3] = 255;
            }
        }
        let img = image::RgbaImage::from_raw(w as u32, h as u32, buf)?;
        let mut out = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut out, image::ImageFormat::Png)
            .ok()?;
        let b64 = base64::engine::general_purpose::STANDARD.encode(out.into_inner());
        Some(format!("data:image/png;base64,{b64}"))
    }
}

pub fn copy_path(path: &str, lang: &str) -> Result<(), String> {
    let text: Vec<u8> = wide(path).iter().flat_map(|c| c.to_le_bytes()).collect();
    put(CF_UNICODETEXT.0 as u32, &text, lang)
}

/// Сами файлы, а не путь: Ctrl+V вставит их в папку, письмо или чат.
pub fn copy_files(paths: &[String], lang: &str) -> Result<(), String> {
    // DROPFILES: где начинается список, точка, признаки; дальше пути через ноль и ещё один ноль
    let mut data: Vec<u8> = [20u32, 0, 0, 0, 1].iter().flat_map(|n| n.to_le_bytes()).collect();
    for p in paths {
        data.extend(wide(p).iter().flat_map(|c| c.to_le_bytes()));
    }
    data.extend([0, 0]);
    put(CF_HDROP.0 as u32, &data, lang)
}

fn put(format: u32, data: &[u8], lang: &str) -> Result<(), String> {
    unsafe {
        if OpenClipboard(None).is_err() {
            return Err(crate::tr(lang, "Не удалось открыть буфер обмена", "Could not open the clipboard").into());
        }
        let _ = EmptyClipboard();
        let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, data.len()) else {
            let _ = CloseClipboard();
            return Err(crate::tr(lang, "Недостаточно памяти для буфера обмена", "Not enough memory for the clipboard").into());
        };
        let ptr = GlobalLock(hmem) as *mut u8;
        if ptr.is_null() {
            let _ = GlobalFree(Some(hmem));
            let _ = CloseClipboard();
            return Err(crate::tr(lang, "Не удалось заблокировать память буфера обмена", "Could not lock clipboard memory").into());
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), ptr, data.len());
        let _ = GlobalUnlock(hmem);
        let res = SetClipboardData(format, Some(windows::Win32::Foundation::HANDLE(hmem.0)));
        let _ = CloseClipboard();
        if res.is_err() {
            let _ = GlobalFree(Some(hmem));
            return Err(crate::tr(lang, "Не удалось скопировать", "Could not copy").into());
        }
    }
    Ok(())
}

/// Перетаскивание файла наружу. Вызывать в главном потоке, пока кнопка мыши зажата.
pub fn drag_out(path: &str, lang: &str) -> Result<(), String> {
    let wpath = wide(path);
    let run = || unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(wpath.as_ptr()), None)?;
        let data: IDataObject = item.BindToHandler(None, &BHID_DataObject)?;
        SHDoDragDrop(None, &data, None, DROPEFFECT_COPY | DROPEFFECT_LINK).map(|_| ())
    };
    run().map_err(|_: windows::core::Error| crate::tr(lang, "Не удалось перетащить файл", "Could not drag the file").into())
}
