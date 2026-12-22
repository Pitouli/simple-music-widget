//! Background thread that owns the sound output (rodio) and the Windows volume, and counts
//! the tracks listened to.

use crate::{stats, volume};
use rodio::cpal::{self, ErrorKind};
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, Source};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

/// Time after which a track counts as listened to.
const LISTENED: Duration = Duration::from_secs(30);
/// Time between two checks for the end of the track: the longest gap between two tracks.
const PLAYING_INTERVAL: Duration = Duration::from_millis(50);
/// Time between two checks of the volume during playback: it can be changed elsewhere.
const VOLUME_INTERVAL: Duration = Duration::from_secs(1);
/// Time the sound output stays open after the music stops, so that it starts again quickly.
/// Not longer: while open, it uses memory and prevents the PC from going to sleep.
const KEEP_OPEN: Duration = Duration::from_secs(60);
/// Time left to a sound output to come back, for instance when the PC wakes up, and time between
/// two attempts.
const RECOVERY: Duration = Duration::from_secs(10);
const RECOVERY_INTERVAL: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    NoSoundOutput,
    FileNotFound,
    UnreadableFile,
}

pub enum Command {
    /// The user started the music: count it, unmute Windows and replace a volume at zero by this
    /// fraction, if any.
    Launch(Option<f32>),
    /// Play this file instead of the current one. The number identifies the request.
    Play(u64, PathBuf),
    Stop,
    /// Change the Windows volume by this fraction.
    ChangeVolume(f32),
}

pub enum Event {
    Started(u64),
    Finished(u64),
    Failed(u64, Error),
    Volume(Option<(u32, bool)>),
}

/// The thread ends when the sender of commands is dropped. `notify` is called after each event.
pub fn spawn(notify: impl Fn() + Send + 'static) -> (Sender<Command>, Receiver<Event>) {
    let (command_tx, commands) = channel();
    let (event_tx, events) = channel();
    std::thread::spawn(move || {
        volume::init();
        let send = move |event| {
            let _ = event_tx.send(event);
            notify();
        };
        Sound { send, output: Output::default(), wanted: None, playing: None, volume: None }.run(&commands);
    });
    (command_tx, events)
}

struct Playing {
    request: u64,
    path: PathBuf,
    /// The sound output was lost: since when, and where the track was.
    interrupted: Option<(Instant, Duration)>,
    /// Start of the track, until it is counted as listened to.
    uncounted_since: Option<Instant>,
}

struct Sound<F: Fn(Event)> {
    send: F,
    output: Output,
    /// Track to start.
    wanted: Option<(u64, PathBuf)>,
    playing: Option<Playing>,
    /// Last volume sent.
    volume: Option<(u32, bool)>,
}

impl<F: Fn(Event)> Sound<F> {
    fn run(mut self, commands: &Receiver<Command>) {
        self.check_volume();
        let mut volume_checked = Instant::now();
        let mut idle_since = Instant::now();
        loop {
            let command = if self.wanted.is_some() {
                commands.recv_timeout(Duration::ZERO)
            } else if let Some(playing) = &self.playing {
                let interval = if playing.interrupted.is_some() { RECOVERY_INTERVAL } else { PLAYING_INTERVAL };
                commands.recv_timeout(interval)
            } else if self.output.is_open() {
                commands.recv_timeout(KEEP_OPEN.saturating_sub(idle_since.elapsed()))
            } else {
                commands.recv().map_err(RecvTimeoutError::from)
            };
            match command {
                // Handle all the waiting commands before starting a track: only the last one
                // matters if the user clicks quickly.
                Ok(command) => {
                    self.handle(command);
                    idle_since = Instant::now();
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {}
            }

            if let Some((request, path)) = self.wanted.take() {
                if !self.output.is_open() && self.output.open().is_ok() {
                    // That was slow: check for new commands first.
                    self.wanted = Some((request, path));
                    continue;
                }
                self.start(request, path);
            } else if self.playing.is_some() {
                self.follow_track();
                if volume_checked.elapsed() >= VOLUME_INTERVAL {
                    volume_checked = Instant::now();
                    self.check_volume();
                }
            } else {
                self.output.close();
            }
            idle_since = if self.playing.is_some() { Instant::now() } else { idle_since };
        }
    }

    fn handle(&mut self, command: Command) {
        match command {
            Command::Launch(volume_from_zero) => {
                volume::prepare(volume_from_zero);
                self.check_volume();
                stats::record_play();
            }
            Command::Play(request, path) => {
                self.silence();
                self.wanted = Some((request, path));
            }
            Command::Stop => self.silence(),
            Command::ChangeVolume(delta) => {
                volume::change(delta);
                self.check_volume();
            }
        }
    }

    fn silence(&mut self) {
        self.output.stop();
        self.playing = None;
        self.wanted = None;
    }

    fn start(&mut self, request: u64, path: PathBuf) {
        match self.output.play(&path, Duration::ZERO) {
            Ok(()) => {
                let uncounted_since = Some(Instant::now());
                self.playing = Some(Playing { request, path, interrupted: None, uncounted_since });
                (self.send)(Event::Started(request));
            }
            Err(error) => (self.send)(Event::Failed(request, error)),
        }
    }

    fn follow_track(&mut self) {
        let Some(playing) = &mut self.playing else { return };
        if self.output.is_lost() {
            playing.interrupted = Some((Instant::now(), self.output.position()));
            self.output.close();
        }
        if let Some((since, position)) = playing.interrupted {
            match self.output.play(&playing.path, position) {
                Ok(()) => playing.interrupted = None,
                Err(Error::NoSoundOutput) if since.elapsed() < RECOVERY => {}
                Err(error) => {
                    let request = playing.request;
                    self.playing = None;
                    (self.send)(Event::Failed(request, error));
                }
            }
            return;
        }
        let finished = self.output.is_finished();
        if playing.uncounted_since.is_some_and(|start| finished || start.elapsed() >= LISTENED) {
            playing.uncounted_since = None;
            stats::record_track();
        }
        if finished {
            let request = playing.request;
            self.playing = None;
            (self.send)(Event::Finished(request));
        }
    }

    fn check_volume(&mut self) {
        let volume = volume::state();
        if self.volume != volume {
            self.volume = volume;
            (self.send)(Event::Volume(volume));
        }
    }
}

#[derive(Default)]
struct Output {
    /// Declared before `device`, to be dropped first.
    player: Option<Player>,
    device: Option<MixerDeviceSink>,
    /// Set when `device` stops working: unplugged, or no longer the default one of Windows.
    lost: Arc<AtomicBool>,
    /// Where the current track was started.
    start: Duration,
}

impl Output {
    fn is_open(&self) -> bool {
        self.device.is_some()
    }

    fn is_lost(&self) -> bool {
        self.lost.load(Relaxed)
    }

    fn open(&mut self) -> Result<&MixerDeviceSink, Error> {
        if self.device.is_none() {
            // A new flag: the previous device may still report errors.
            self.lost = Arc::default();
            let lost = self.lost.clone();
            let on_error = move |error: cpal::Error| {
                // The others are only glitches.
                if !matches!(error.kind(), ErrorKind::Xrun | ErrorKind::DeviceChanged | ErrorKind::RealtimeDenied) {
                    lost.store(true, Relaxed);
                }
            };
            let mut device = DeviceSinkBuilder::from_default_device()
                .and_then(|builder| builder.with_error_callback(on_error).open_stream())
                // Tries the other devices and settings.
                .or_else(|_| DeviceSinkBuilder::open_default_sink())
                .map_err(|_| Error::NoSoundOutput)?;
            device.log_on_drop(false);
            self.device = Some(device);
        }
        self.device.as_ref().ok_or(Error::NoSoundOutput)
    }

    /// Plays a file from `start` on.
    fn play(&mut self, path: &Path, start: Duration) -> Result<(), Error> {
        self.stop();
        let device = self.open()?;
        let file = std::fs::File::open(path).map_err(|_| Error::FileNotFound)?;
        let mut source = Decoder::try_from(file).map_err(|_| Error::UnreadableFile)?;
        // From the beginning if the file does not allow it.
        let sought = !start.is_zero() && source.try_seek(start).is_ok();
        let player = Player::connect_new(device.mixer());
        player.append(source);
        self.player = Some(player);
        self.start = if sought { start } else { Duration::ZERO };
        Ok(())
    }

    /// How much of the current track was played.
    fn position(&self) -> Duration {
        self.start + self.player.as_ref().map(Player::get_pos).unwrap_or_default()
    }

    fn is_finished(&self) -> bool {
        self.player.as_ref().is_none_or(|player| player.empty())
    }

    /// Dropping the player cuts the sound.
    fn stop(&mut self) {
        self.player = None;
    }

    fn close(&mut self) {
        self.player = None;
        self.device = None;
        self.lost = Arc::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One second of silence, 8 kHz, 8 bits, mono.
    fn silent_wav() -> Vec<u8> {
        const RATE: u32 = 8000;
        let mut wav = Vec::new();
        wav.extend(b"RIFF");
        wav.extend((36 + RATE).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend([1, 0, 1, 0]);
        wav.extend(RATE.to_le_bytes());
        wav.extend(RATE.to_le_bytes());
        wav.extend([1, 0, 8, 0]);
        wav.extend(b"data");
        wav.extend(RATE.to_le_bytes());
        wav.resize(wav.len() + RATE as usize, 128);
        wav
    }

    /// Without `Launch`, which would change the volume of the PC.
    #[test]
    #[ignore = "needs a sound card (silent)"]
    fn plays_reports_and_survives_quick_clicks() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("silence.wav");
        std::fs::write(&path, silent_wav()).unwrap();
        let (commands, events) = spawn(|| {});
        let next = || loop {
            match events.recv_timeout(Duration::from_secs(10)).expect("event from the sound thread") {
                Event::Volume(_) => {}
                Event::Started(request) => return ("started", request),
                Event::Finished(request) => return ("finished", request),
                Event::Failed(request, Error::FileNotFound) => return ("not found", request),
                Event::Failed(request, _) => return ("failed", request),
            }
        };
        for request in 1..=3 {
            commands.send(Command::Play(request, path.clone())).unwrap();
        }
        assert_eq!(next(), ("started", 3), "only the last request counts");
        assert_eq!(next(), ("finished", 3));
        commands.send(Command::Play(4, dir.path().join("missing.mp3"))).unwrap();
        assert_eq!(next(), ("not found", 4));
        commands.send(Command::Play(5, path.clone())).unwrap();
        commands.send(Command::Stop).unwrap();
        commands.send(Command::Play(6, path)).unwrap();
        assert_eq!(next(), ("started", 6));
    }

    #[test]
    #[ignore = "needs a sound card (silent)"]
    fn track_goes_on_where_it_was_after_the_output_is_lost() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("silence.wav");
        std::fs::write(&path, silent_wav()).unwrap();
        let mut sound = Sound { send: |_| {}, output: Output::default(), wanted: None, playing: None, volume: None };
        sound.start(1, path);
        std::thread::sleep(Duration::from_millis(500));
        let before = sound.output.position();
        assert!(before > Duration::from_millis(200), "{before:?}");
        sound.output.lost.store(true, Relaxed);
        sound.follow_track();
        assert!(sound.playing.as_ref().is_some_and(|playing| playing.interrupted.is_none()));
        assert!(!sound.output.is_lost() && !sound.output.is_finished());
        assert!(sound.output.position() >= before);
    }

    #[test]
    #[ignore = "needs a sound card (silent)"]
    fn output_can_be_closed_and_opened_again() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("silence.wav");
        std::fs::write(&path, silent_wav()).unwrap();
        let mut output = Output::default();
        for _ in 0..2 {
            output.play(&path, Duration::ZERO).unwrap();
            assert!(output.is_open() && !output.is_finished());
            output.close();
            assert!(!output.is_open() && output.is_finished());
        }
        std::fs::write(&path, "not music").unwrap();
        assert_eq!(output.play(&path, Duration::ZERO), Err(Error::UnreadableFile));
    }
}
