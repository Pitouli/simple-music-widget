//! Windows settings the widget follows: theme, accent color, transparency, text size, language.

use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows_sys::core::{PCWSTR, w};

const PERSONALIZE_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");

/// "Transparency effects" setting (Settings › Personalization › Colors).
pub fn transparency_enabled() -> bool {
    read_hkcu_dword(PERSONALIZE_KEY, w!("EnableTransparency")).is_none_or(|v| v != 0)
}

/// True if the "Windows mode" (taskbar, Start menu) is light.
/// To try a theme without changing the setting: environment variable `SMW_THEME=light` or `dark`.
pub fn light_theme() -> bool {
    match std::env::var("SMW_THEME").as_deref() {
        Ok("light") => true,
        Ok("dark") => false,
        _ => read_hkcu_dword(PERSONALIZE_KEY, w!("SystemUsesLightTheme")).is_some_and(|v| v != 0),
    }
}

/// "Make text bigger" setting (Ease of Access › Display) as a factor, 1.0 to 2.25.
/// Display scaling (DPI) is separate and handled by the window.
pub fn text_scale() -> f32 {
    read_hkcu_dword(w!("Software\\Microsoft\\Accessibility"), w!("TextScaleFactor"))
        .map_or(1.0, |percent| (percent as f32 / 100.0).clamp(1.0, 2.25))
}

/// Accent color chosen in Windows (Personalization › Colors), as RGB.
pub fn accent_color() -> Option<[u8; 3]> {
    read_hkcu_dword(w!("Software\\Microsoft\\Windows\\DWM"), w!("AccentColor")).map(rgb_from_abgr)
}

/// Primary language identifier (`LANG_*`) of the Windows user interface.
pub fn ui_language() -> u16 {
    // The low 10 bits hold the language, the others the country.
    (unsafe { GetUserDefaultUILanguage() }) & 0x3FF
}

fn rgb_from_abgr(color: u32) -> [u8; 3] {
    let [r, g, b, _] = color.to_le_bytes();
    [r, g, b]
}

fn read_hkcu_dword(key: PCWSTR, value: PCWSTR) -> Option<u32> {
    let mut data: u32 = 0;
    let mut size = size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            value,
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&raw mut data).cast(),
            &mut size,
        )
    };
    (status == 0).then_some(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accent_color_is_stored_as_abgr() {
        assert_eq!(rgb_from_abgr(0xFFD7_7800), [0x00, 0x78, 0xD7]);
    }
}
