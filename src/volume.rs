//! Master volume of Windows (Core Audio), on the default output device.

use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx};
use windows::core::Result;

/// To be called once by the thread that uses the other functions.
pub fn init() {
    // Fails if the thread is already initialized in another way, which works too.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
}

/// Asked for again each time: the default output device may change.
fn endpoint() -> Result<IAudioEndpointVolume> {
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)
    }
}

/// Current volume (0 to 100) and mute state, if there is a sound output.
pub fn state() -> Option<(u32, bool)> {
    let read = || unsafe {
        let endpoint = endpoint()?;
        Result::Ok((endpoint.GetMasterVolumeLevelScalar()?, endpoint.GetMute()?.as_bool()))
    };
    read().ok().map(|(level, muted)| ((level * 100.0).round() as u32, muted))
}

/// Changes the volume by `delta` (a fraction, e.g. 0.1) and unmutes.
pub fn change(delta: f32) {
    set(|level| stepped(level, delta));
}

/// When the music starts: unmutes Windows and, if the volume is at zero, raises it to `from_zero`
/// (a fraction), if any.
pub fn prepare(from_zero: Option<f32>) {
    set(|level| starting_level(level, from_zero));
}

/// Unmutes, and replaces the level by the result of `new_level`. Without a sound output, there is
/// nothing to do.
fn set(new_level: impl FnOnce(f32) -> f32) {
    let write = || unsafe {
        let endpoint = endpoint()?;
        let level = endpoint.GetMasterVolumeLevelScalar()?;
        let new_level = new_level(level);
        if new_level != level {
            endpoint.SetMasterVolumeLevelScalar(new_level, std::ptr::null())?;
        }
        endpoint.SetMute(false, std::ptr::null())
    };
    let _ = write();
}

/// Only replaces a level shown as 0 %.
fn starting_level(level: f32, from_zero: Option<f32>) -> f32 {
    if level < 0.005 { from_zero.unwrap_or(level) } else { level }
}

/// New level, rounded to the nearest 10 %.
fn stepped(level: f32, delta: f32) -> f32 {
    (((level + delta) * 10.0).round() / 10.0).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_moves_by_whole_tenths_and_stays_in_range() {
        assert_eq!(stepped(0.5, 0.1), 0.6);
        assert_eq!(stepped(0.47, 0.1), 0.6);
        assert_eq!(stepped(0.04, -0.1), 0.0);
        assert_eq!(stepped(0.98, 0.1), 1.0);
    }

    #[test]
    fn only_a_volume_at_zero_is_raised_when_the_music_starts() {
        assert_eq!(starting_level(0.0, Some(0.3)), 0.3);
        assert_eq!(starting_level(0.0, None), 0.0);
        assert_eq!(starting_level(0.01, Some(0.3)), 0.01);
        assert_eq!(starting_level(0.8, Some(0.3)), 0.8);
    }
}
