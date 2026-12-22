//! Everything that talks to the Windows desktop: the window glued to the wallpaper,
//! the native blur, the system appearance settings and the process life cycle.

pub mod blur;
pub mod canvas;
pub mod instance;
pub mod system;
pub mod window;

use windows_sys::core::{PCWSTR, w};

const WINDOW_TITLE: PCWSTR = w!("Simple Music Widget");
const WINDOW_CLASS: PCWSTR = w!("SimpleMusicWidget");
