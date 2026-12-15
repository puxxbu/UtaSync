use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{
    DWMNCRP_DISABLED, DWMNCRP_USEWINDOWSTYLE, DWMWA_BORDER_COLOR, DWMWA_NCRENDERING_POLICY,
    DwmSetWindowAttribute,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, GetWindowLongPtrW, HWND_NOTOPMOST, HWND_TOPMOST, SWP_FRAMECHANGED, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, WS_BORDER, WS_CAPTION,
    WS_DLGFRAME, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
};

const E_INVALIDARG: u32 = 0x8007_0057;
const DWMWA_COLOR_NONE: u32 = 0xFFFF_FFFE;
const DWMWA_COLOR_DEFAULT: u32 = 0xFFFF_FFFF;

/// Updates the z-order of the GPUI window without changing its focus or size.
pub fn set_always_on_top(window: &gpui::Window, enabled: bool) -> Result<(), String> {
    let handle = HasWindowHandle::window_handle(window).map_err(|error| error.to_string())?;
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return Err("Window handle is not a Windows window".into());
    };
    let hwnd = HWND(handle.hwnd.get() as *mut core::ffi::c_void);
    let insert_after = if enabled {
        HWND_TOPMOST
    } else {
        HWND_NOTOPMOST
    };
    // The borrowed handle remains valid during this call on the window's thread.
    unsafe {
        SetWindowPos(
            hwnd,
            Some(insert_after),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    }
    .map_err(|error| error.to_string())
}

/// Hides or restores the OS window border and DWM non-client frame on both Windows 10 and 11.
pub fn set_border_hidden(
    window: &gpui::Window,
    hidden: bool,
    original_style: &mut Option<isize>,
) -> Result<(), String> {
    let handle = HasWindowHandle::window_handle(window).map_err(|error| error.to_string())?;
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return Err("Window handle is not a Windows window".into());
    };
    let hwnd = HWND(handle.hwnd.get() as *mut core::ffi::c_void);

    // Nothing to restore if we have never hidden the border yet.
    if !hidden && original_style.is_none() {
        return Ok(());
    }

    let current_style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) };
    let frame_mask = (WS_THICKFRAME
        | WS_CAPTION
        | WS_BORDER
        | WS_DLGFRAME
        | WS_SYSMENU
        | WS_MINIMIZEBOX
        | WS_MAXIMIZEBOX)
        .0 as isize;

    let desired_style = if hidden {
        let saved = *original_style.get_or_insert(current_style);
        (saved & !frame_mask) | (WS_POPUP.0 as isize)
    } else {
        original_style.take().unwrap_or(current_style)
    };

    if desired_style != current_style {
        unsafe {
            SetWindowLongPtrW(hwnd, GWL_STYLE, desired_style);
        }
    }

    // Disable DWM non-client rendering (border + drop shadow) while hidden; works on Win10 & Win11.
    let ncrp: u32 = if hidden {
        DWMNCRP_DISABLED.0 as u32
    } else {
        DWMNCRP_USEWINDOWSTYLE.0 as u32
    };
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_NCRENDERING_POLICY,
            &ncrp as *const u32 as *const core::ffi::c_void,
            std::mem::size_of_val(&ncrp) as u32,
        )
    };

    // Also update DWMWA_BORDER_COLOR when supported (Windows 11 build 22000+); ignore E_INVALIDARG on Win10.
    let color: u32 = if hidden {
        DWMWA_COLOR_NONE
    } else {
        DWMWA_COLOR_DEFAULT
    };
    if let Err(error) = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &color as *const u32 as *const core::ffi::c_void,
            std::mem::size_of_val(&color) as u32,
        )
    } && error.code().0 as u32 != E_INVALIDARG
    {
        return Err(error.to_string());
    }

    if desired_style != current_style {
        unsafe {
            SetWindowPos(
                hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            )
        }
        .map_err(|error| error.to_string())?;
    }

    Ok(())
}
