use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_BORDER_COLOR};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowLongPtrW, SetWindowLongPtrW, GWL_STYLE, HWND_NOTOPMOST, HWND_TOPMOST,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, WS_THICKFRAME,
};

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

pub fn set_border_hidden(window: &gpui::Window, hidden: bool, original_resize: &mut Option<bool>) -> Result<(), String> {
    let handle = HasWindowHandle::window_handle(window).map_err(|error| error.to_string())?;
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return Err("Window handle is not a Windows window".into());
    };
    let hwnd = HWND(handle.hwnd.get() as *mut core::ffi::c_void);
    let color: u32 = if hidden { 0xFFFF_FFFE } else { 0xFFFF_FFFF };
    let result = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &color as *const u32 as *const core::ffi::c_void,
            std::mem::size_of_val(&color) as u32,
        )
    };
    match result {
        Ok(()) => Ok(()),
        Err(error) if error.code().0 as u32 == 0x80070057 => {
            let style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) };
            let resize_flag = WS_THICKFRAME.0 as isize;
            if hidden {
                *original_resize = Some(style & resize_flag != 0);
            }
            let desired = if hidden { style & !resize_flag } else if original_resize.take().unwrap_or(false) { style | resize_flag } else { style };
            if desired != style {
                unsafe { SetWindowLongPtrW(hwnd, GWL_STYLE, desired); }
                unsafe { SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED) }
                    .map_err(|error| error.to_string())?;
            }
            Ok(())
        }
        Err(error) => Err(error.to_string()),
    }
}
