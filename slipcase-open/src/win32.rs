//! What more than one Windows arm asks of Win32.
//
// Author: David M. Anderson
// Built with AI assistance (Claude, Anthropic)

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt as _;

/// `text` as Win32 takes it, with the null that ends it.
pub(crate) fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Enter the multi-threaded apartment `WinRT` needs, on this thread.
///
/// A thread that already chose an apartment keeps it, and what is called next
/// says so by failing.
#[allow(unsafe_code)]
pub(crate) fn multithreaded_apartment() {
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
    // SAFETY: the documented entry point, with no reserved parameter. Nothing
    // uninitializes it: the apartment lasts as long as the thread does.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
}
