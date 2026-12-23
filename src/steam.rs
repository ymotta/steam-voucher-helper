//! Steam addresses.

use crate::codes::Code;

/// Shows which account the browser is signed in to.
pub const ACCOUNT_URL: &str = "https://store.steampowered.com/account/";

/// Address that fills in and submits a wallet code.
///
/// Steam validates the code as soon as the page loads if the browser is signed
/// in. This is not documented by Valve (observed in December 2026).
///
/// A [`Code`] only holds `A-Z`, `0-9` and `-`, so it needs no escaping.
pub fn redeem_url(code: &Code) -> String {
    format!(
        "https://store.steampowered.com/account/redeemwalletcode?code={}",
        code.as_str()
    )
}

/// Opens an address in the default browser. Returns whether it could be started.
///
/// Windows does it, as when a link is clicked in any program: it knows how to
/// start every browser, including those of the Microsoft Store.
///
/// See <https://learn.microsoft.com/windows/win32/api/shellapi/nf-shellapi-shellexecuteexw>
#[cfg(windows)]
pub fn open_in_browser(url: &str) -> bool {
    use std::ptr;
    use windows_sys::Win32::System::Com::{
        COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
    };
    use windows_sys::Win32::UI::Shell::{
        SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let url: Vec<u16> = url.encode_utf16().chain([0]).collect();
    let mut request = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        // Wait until the browser is started, because the command line program
        // ends right after the last page. The caller reports the errors.
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpFile: url.as_ptr(),
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };
    // SAFETY: `request` is complete, and `url` ends with a zero and outlives the
    // call. COM, which some browsers need to start, is released if it was started.
    unsafe {
        let com = CoInitializeEx(
            ptr::null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
        );
        let opened = ShellExecuteExW(&mut request) != 0;
        if com >= 0 {
            CoUninitialize();
        }
        opened
    }
}

#[cfg(not(windows))]
pub fn open_in_browser(url: &str) -> bool {
    webbrowser::open(url).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codes::find_codes;

    #[test]
    fn builds_the_redeem_address() {
        let code = &find_codes("AAAAA-BBBBB-CCCCC")[0];
        assert_eq!(
            redeem_url(code),
            "https://store.steampowered.com/account/redeemwalletcode?code=AAAAA-BBBBB-CCCCC"
        );
    }
}
