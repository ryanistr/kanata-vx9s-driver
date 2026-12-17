//! Host integration that differs between Windows and Linux desktops.
//!
//! Everything here is about the desktop, not the mouse protocol: where
//! profiles live, the reduced-motion preference, OS pointer speed and window
//! identity. Linux has no portable API for OS pointer speed, so those calls
//! are no-ops and `POINTER_SETTINGS` tells the UI to explain that.

use std::path::PathBuf;

/// Linux has no system-wide pointer speed/scroll API that an application may
/// write; the mouse's own DPI stages are device-side and unaffected.
pub const POINTER_SETTINGS: bool = cfg!(windows);

#[cfg(windows)]
mod host {
    use anyhow::{bail, Result};
    use std::path::PathBuf;

    const SPEEDS: [u32; 11] = [1, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20];

    fn spi_get(code: u32) -> u32 {
        let mut value: u32 = 0;
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::SystemParametersInfoW(
                code, 0, &mut value as *mut u32 as *mut core::ffi::c_void, 0);
        }
        value
    }

    fn spi_set(code: u32, param: usize, value: usize) -> Result<()> {
        let ok = unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::SystemParametersInfoW(
                code, param as u32, value as *mut core::ffi::c_void, 3)
        };
        if ok == 0 { bail!("Windows settings update failed"); }
        Ok(())
    }

    pub fn data_dir() -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
        base.join("VX9S-Standalone")
    }

    pub fn motion_enabled() -> bool {
        spi_get(windows_sys::Win32::UI::WindowsAndMessaging::SPI_GETCLIENTAREAANIMATION) != 0
    }

    pub fn pointer_settings() -> Option<(i32, i32)> {
        let speed = spi_get(112);
        let dpi = (1..=11).min_by_key(|i| (SPEEDS[(i - 1) as usize] as i32 - speed as i32).abs()).unwrap_or(6);
        let wheel = spi_get(104).clamp(1, 11) as i32;
        Some((dpi, wheel))
    }

    pub fn set_pointer_speed(dpi: i32) -> Result<()> {
        spi_set(113, 0, SPEEDS[(dpi - 1) as usize] as usize)
    }

    pub fn set_scroll_speed(wheel: i32) -> Result<()> {
        spi_set(105, wheel as usize, 0)
    }

    pub fn init_process() {
        unsafe {
            let app_id: Vec<u16> = "VX9S.Standalone.Mouse\0".encode_utf16().collect();
            windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(app_id.as_ptr());
        }
    }

    pub fn window_app_id() -> Option<&'static str> { None }
}

#[cfg(target_os = "linux")]
mod host {
    use anyhow::Result;
    use std::ffi::OsString;
    use std::path::PathBuf;
    use std::process::Command;

    fn config_base(xdg: Option<OsString>, home: Option<OsString>) -> PathBuf {
        xdg.map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| home.map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|| PathBuf::from("."))
    }

    pub fn data_dir() -> PathBuf {
        config_base(std::env::var_os("XDG_CONFIG_HOME"), std::env::var_os("HOME")).join("vx9s-standalone")
    }

    pub fn motion_enabled() -> bool {
        if let Some(v) = std::env::var_os("VX9S_REDUCED_MOTION") {
            let v = v.to_string_lossy().to_ascii_lowercase();
            return !matches!(v.as_str(), "1" | "true" | "yes" | "on");
        }
        match Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", "enable-animations"])
            .output()
        {
            Ok(out) if out.status.success() => {
                !String::from_utf8_lossy(&out.stdout).trim().eq_ignore_ascii_case("false")
            }
            _ => true,
        }
    }

    pub fn pointer_settings() -> Option<(i32, i32)> { None }

    pub fn set_pointer_speed(_dpi: i32) -> Result<()> { Ok(()) }

    pub fn set_scroll_speed(_wheel: i32) -> Result<()> { Ok(()) }

    pub fn init_process() {}

    pub fn window_app_id() -> Option<&'static str> { Some("kanata-vx9s") }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn config_dir_prefers_absolute_xdg_then_home() {
            let xdg = Some(OsString::from("/srv/config"));
            let home = Some(OsString::from("/home/user"));
            assert_eq!(config_base(xdg, home.clone()), PathBuf::from("/srv/config"));
            assert_eq!(config_base(Some(OsString::from("relative")), home.clone()), PathBuf::from("/home/user/.config"));
            assert_eq!(config_base(None, home), PathBuf::from("/home/user/.config"));
            assert_eq!(config_base(None, None), PathBuf::from("."));
        }
    }
}

pub fn data_dir() -> PathBuf { host::data_dir() }
pub fn motion_enabled() -> bool { host::motion_enabled() }
pub fn pointer_settings() -> Option<(i32, i32)> { host::pointer_settings() }
pub fn set_pointer_speed(dpi: i32) -> anyhow::Result<()> { host::set_pointer_speed(dpi) }
pub fn set_scroll_speed(wheel: i32) -> anyhow::Result<()> { host::set_scroll_speed(wheel) }
pub fn init_process() { host::init_process() }
pub fn window_app_id() -> Option<&'static str> { host::window_app_id() }
