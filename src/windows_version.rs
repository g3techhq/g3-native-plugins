//! The version resource `dx bundle` writes into a Windows executable, which
//! app info reports and notifications name the app from.

use std::ffi::c_void;
use std::path::Path;

use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::core::{HSTRING, PCWSTR};

/// The string fields of one executable's version resource, in its first
/// language. `None` for an executable without one (`cargo run`).
pub(crate) struct VersionStrings {
    block: Vec<u8>,
    table: String,
}

impl VersionStrings {
    pub(crate) fn of(exe: &Path) -> Option<Self> {
        let path = HSTRING::from(exe.as_os_str());
        // SAFETY: the path outlives both calls, and the buffer is `size` long.
        let size = unsafe { GetFileVersionInfoSizeW(&path, None) };
        if size == 0 {
            return None;
        }
        let mut block = vec![0u8; size as usize];
        unsafe { GetFileVersionInfoW(&path, None, size, block.as_mut_ptr().cast()) }.ok()?;
        let (value, length) = query(&block, "\\VarFileInfo\\Translation")?;
        if length < 4 {
            return None;
        }
        // SAFETY: the translation table holds at least one (language, code
        // page) pair of u16s.
        let [language, code_page] = unsafe { std::ptr::read_unaligned(value.cast::<[u16; 2]>()) };
        let table = format!("\\StringFileInfo\\{language:04x}{code_page:04x}");
        Some(Self { block, table })
    }

    /// A field such as `ProductName` or `FileVersion`, trimmed; `None` when
    /// missing or empty.
    pub(crate) fn get(&self, name: &str) -> Option<String> {
        let (value, length) = query(&self.block, &format!("{}\\{name}", self.table))?;
        // SAFETY: `length` counts the UTF-16 units VerQueryValueW returned,
        // the terminating NUL among them, inside `block`.
        let units = unsafe { std::slice::from_raw_parts(value.cast::<u16>(), length as usize) };
        let text = String::from_utf16_lossy(units);
        let text = text.trim_end_matches('\0').trim();
        (!text.is_empty()).then(|| text.to_string())
    }
}

fn query(block: &[u8], path: &str) -> Option<(*const c_void, u32)> {
    let path = HSTRING::from(path);
    let mut value: *mut c_void = std::ptr::null_mut();
    let mut length = 0u32;
    // SAFETY: `block` is a version resource GetFileVersionInfoW filled, and
    // the result points into it.
    let found = unsafe {
        VerQueryValueW(
            block.as_ptr().cast(),
            PCWSTR(path.as_ptr()),
            &mut value,
            &mut length,
        )
    };
    (found.as_bool() && !value.is_null() && length > 0).then_some((value.cast_const(), length))
}
