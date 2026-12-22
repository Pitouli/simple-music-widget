// No console window in the release build.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod cli;
mod config;
mod covers;
mod desktop;
mod i18n;
mod library;
mod queue;
mod scanner;
mod sound;
mod stats;
mod storage;
mod ui;
mod volume;

use cli::{Command, RunOptions};
use config::Config;
use desktop::{instance, window};
use std::time::Duration;

fn main() {
    match cli::parse(std::env::args().skip(1)) {
        Command::Quit => instance::quit_running_instance(),
        Command::Uninstall => {
            instance::quit_running_instance();
            instance::set_autostart(false);
            Config { start_with_windows: false, ..Config::load() }.save();
        }
        Command::Run(options) => run(options),
    }
}

fn run(options: RunOptions) {
    if options.relaunched {
        // Give Explorer time to come back.
        std::thread::sleep(Duration::from_secs(4));
    }
    if !instance::acquire_single_instance() {
        return;
    }

    let mut config = Config::load();
    if let Some(always_on_top) = options.always_on_top {
        config.always_on_top = always_on_top;
        config.save();
    }
    // Written again at each launch, to follow the exe if it was moved.
    instance::set_autostart(config.start_with_windows);
    let _ = std::fs::create_dir_all(config.music_dir());

    if ui::run(config) && !window::quit_requested() {
        // Nobody asked the widget to stop: the window belongs to the desktop, and Windows
        // destroys it when Explorer restarts.
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe).arg(cli::RELAUNCHED).spawn();
        }
    }
}
