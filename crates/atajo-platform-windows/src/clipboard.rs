use std::ffi::c_void;
use std::ptr::copy_nonoverlapping;
use std::thread;
use std::time::Duration;

use atajo_platform::{PlatformError, PlatformResult};
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::Graphics::Gdi::{
    CopyEnhMetaFileW, DeleteEnhMetaFile, DeleteObject, HENHMETAFILE, HGDIOBJ,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData, OpenClipboard,
    SetClipboardData,
};
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};
use windows::Win32::System::Ole::{
    CF_BITMAP, CF_ENHMETAFILE, CF_METAFILEPICT, CF_OWNERDISPLAY, CF_PALETTE, CF_UNICODETEXT,
};
use windows::Win32::UI::WindowsAndMessaging::{CopyImage, IMAGE_BITMAP, IMAGE_FLAGS};

const OPEN_ATTEMPTS: u32 = 20;
const RETRY_DELAY: Duration = Duration::from_millis(10);

enum SavedItem {
    Memory { format: u32, bytes: Vec<u8> },
    Bitmap(usize),
    EnhMetaFile(usize),
}

pub struct ClipboardSnapshot {
    items: Vec<SavedItem>,
}

impl ClipboardSnapshot {
    pub fn capture() -> Result<Self, PlatformError> {
        open()?;
        let items = capture_open();
        unsafe {
            let _ = CloseClipboard();
        }
        Ok(Self { items })
    }

    pub fn restore(self) -> PlatformResult {
        open()?;
        let result = self.restore_open();
        unsafe {
            let _ = CloseClipboard();
        }
        result
    }

    fn restore_open(self) -> PlatformResult {
        unsafe { EmptyClipboard() }.map_err(|err| {
            PlatformError::new(format!("No pude restaurar el portapapeles: {err}"))
        })?;
        for item in self.items {
            match item {
                SavedItem::Memory { format, bytes } => {
                    let Some(global) = alloc_global(&bytes) else {
                        continue;
                    };
                    if unsafe { SetClipboardData(format, Some(HANDLE(global.0))) }.is_err() {
                        unsafe {
                            let _ = GlobalFree(Some(global));
                        }
                    }
                }
                SavedItem::Bitmap(bitmap) => {
                    if unsafe {
                        SetClipboardData(CF_BITMAP.0 as u32, Some(HANDLE(bitmap as *mut c_void)))
                    }
                    .is_err()
                    {
                        unsafe {
                            let _ = DeleteObject(HGDIOBJ(bitmap as *mut c_void));
                        }
                    }
                }
                SavedItem::EnhMetaFile(metafile) => {
                    if unsafe {
                        SetClipboardData(
                            CF_ENHMETAFILE.0 as u32,
                            Some(HANDLE(metafile as *mut c_void)),
                        )
                    }
                    .is_err()
                    {
                        unsafe {
                            let _ = DeleteEnhMetaFile(Some(HENHMETAFILE(metafile as *mut c_void)));
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

pub fn clear() -> PlatformResult {
    open()?;
    let result = unsafe { EmptyClipboard() };
    unsafe {
        let _ = CloseClipboard();
    }
    result.map_err(|err| PlatformError::new(format!("No pude limpiar el portapapeles: {err}")))
}

pub fn read_text() -> Option<String> {
    if open().is_err() {
        return None;
    }
    let text = read_text_open();
    unsafe {
        let _ = CloseClipboard();
    }
    text
}

fn open() -> PlatformResult {
    for attempt in 0..OPEN_ATTEMPTS {
        if unsafe { OpenClipboard(None) }.is_ok() {
            return Ok(());
        }
        if attempt + 1 < OPEN_ATTEMPTS {
            thread::sleep(RETRY_DELAY);
        }
    }
    Err(PlatformError::new(
        "No pude abrir el portapapeles. Otro programa lo está usando.",
    ))
}

fn read_text_open() -> Option<String> {
    let handle = unsafe { GetClipboardData(CF_UNICODETEXT.0 as u32) }.ok()?;
    if handle.0.is_null() {
        return None;
    }
    let global = HGLOBAL(handle.0);
    let ptr = unsafe { GlobalLock(global) } as *const u16;
    if ptr.is_null() {
        return None;
    }
    let mut len = 0usize;
    while unsafe { *ptr.add(len) } != 0 {
        len += 1;
    }
    let units = unsafe { std::slice::from_raw_parts(ptr, len) };
    let text = String::from_utf16_lossy(units);
    unsafe {
        let _ = GlobalUnlock(global);
    }
    (!text.is_empty()).then_some(text)
}

fn capture_open() -> Vec<SavedItem> {
    let mut items = Vec::new();
    let mut format = 0u32;
    loop {
        format = unsafe { EnumClipboardFormats(format) };
        if format == 0 {
            break;
        }
        let Ok(handle) = (unsafe { GetClipboardData(format) }) else {
            continue;
        };
        if handle.0.is_null() {
            continue;
        }
        let item = if format == CF_BITMAP.0 as u32 {
            match unsafe { CopyImage(handle, IMAGE_BITMAP, 0, 0, IMAGE_FLAGS(0)) } {
                Ok(copy) if !copy.0.is_null() => Some(SavedItem::Bitmap(copy.0 as usize)),
                _ => None,
            }
        } else if format == CF_ENHMETAFILE.0 as u32 {
            let copy = unsafe { CopyEnhMetaFileW(HENHMETAFILE(handle.0), None) };
            (!copy.0.is_null()).then_some(SavedItem::EnhMetaFile(copy.0 as usize))
        } else if is_skip_format(format) {
            None
        } else {
            copy_memory(format, handle)
        };
        if let Some(item) = item {
            items.push(item);
        }
    }
    items
}

fn is_skip_format(format: u32) -> bool {
    let owner_display_first = CF_OWNERDISPLAY.0 as u32;
    format == CF_METAFILEPICT.0 as u32
        || format == CF_PALETTE.0 as u32
        || (owner_display_first..=owner_display_first + 0x0F).contains(&format)
        || (0x200..=0x3FF).contains(&format)
}

fn copy_memory(format: u32, handle: HANDLE) -> Option<SavedItem> {
    let global = HGLOBAL(handle.0);
    let size = unsafe { GlobalSize(global) };
    if size == 0 {
        return None;
    }
    let ptr = unsafe { GlobalLock(global) } as *const u8;
    if ptr.is_null() {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(ptr, size) }.to_vec();
    unsafe {
        let _ = GlobalUnlock(global);
    }
    Some(SavedItem::Memory { format, bytes })
}

fn alloc_global(bytes: &[u8]) -> Option<HGLOBAL> {
    let global = unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1)) }.ok()?;
    let ptr = unsafe { GlobalLock(global) } as *mut u8;
    if ptr.is_null() {
        unsafe {
            let _ = GlobalFree(Some(global));
        }
        return None;
    }
    unsafe { copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len()) };
    unsafe {
        let _ = GlobalUnlock(global);
    }
    Some(global)
}
