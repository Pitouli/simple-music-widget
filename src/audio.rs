//! Playback of the play queue. The interface only updates the queue, at once: opening the
//! sound output can take more than a second, so all the slow work is done by the
//! [`crate::sound`] thread.

use crate::library::Album;
use crate::queue::Queue;
use crate::sound::{self, Command, Event};
use std::sync::mpsc::{Receiver, Sender};

pub use crate::sound::Error;

pub struct Audio {
    commands: Sender<Command>,
    events: Receiver<Event>,
    queue: Option<Queue>,
    error: Option<Error>,
    /// Number of the last track sent to the sound thread, to ignore events about older ones.
    request: u64,
    /// Tracks that could not be played since the last one that could.
    failures: usize,
    /// Windows volume (0 to 100) and mute state.
    volume: Option<(u32, bool)>,
    /// Volume that replaces zero when the music starts, as a fraction.
    volume_from_zero: Option<f32>,
}

impl Audio {
    /// `notify` is called when [`Self::update`] has something to do.
    pub fn new(notify: impl Fn() + Send + 'static) -> Self {
        let (commands, events) = sound::spawn(notify);
        Self::with_channels(commands, events)
    }

    pub fn with_channels(commands: Sender<Command>, events: Receiver<Event>) -> Self {
        Self {
            commands,
            events,
            queue: None,
            error: None,
            request: 0,
            failures: 0,
            volume: None,
            volume_from_zero: None,
        }
    }

    /// What is playing, if anything.
    pub fn queue(&self) -> Option<&Queue> {
        self.queue.as_ref()
    }

    pub fn is_playing(&self) -> bool {
        self.queue.is_some()
    }

    pub fn error(&self) -> Option<Error> {
        self.error
    }

    pub fn volume(&self) -> Option<(u32, bool)> {
        self.volume
    }

    /// Volume that replaces zero when the music starts, as a fraction. `None`: leave it at zero.
    pub fn set_volume_from_zero(&mut self, volume: Option<f32>) {
        self.volume_from_zero = volume;
    }

    /// Plays an album from track `start` on, over and over until stopped.
    pub fn play_album(&mut self, albums: &[Album], album: usize, start: usize) {
        self.play(albums, Queue::album(albums, album, start));
    }

    /// Plays every track in random order.
    pub fn play_shuffle(&mut self, albums: &[Album]) {
        self.play(albums, Queue::shuffled(albums, &mut rand::rng()));
    }

    fn play(&mut self, albums: &[Album], queue: Option<Queue>) {
        if queue.is_some() {
            self.queue = queue;
            self.failures = 0;
            self.send(Command::Launch(self.volume_from_zero));
            self.start_current(albums);
        }
    }

    pub fn stop(&mut self) {
        self.queue = None;
        self.send(Command::Stop);
    }

    pub fn next(&mut self, albums: &[Album]) {
        if let Some(queue) = &mut self.queue {
            queue.advance(&mut rand::rng());
            self.start_current(albums);
        }
    }

    pub fn previous(&mut self, albums: &[Album]) {
        if let Some(queue) = &mut self.queue {
            queue.go_back();
            self.start_current(albums);
        }
    }

    /// Changes the Windows volume by `delta` (a fraction, e.g. 0.1).
    pub fn change_volume(&self, delta: f32) {
        self.send(Command::ChangeVolume(delta));
    }

    /// Takes the news of the sound thread into account.
    pub fn update(&mut self, albums: &[Album]) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::Volume(volume) => self.volume = volume,
                Event::Started(request) if self.is_current(request) => {
                    self.failures = 0;
                    self.error = None;
                }
                Event::Finished(request) if self.is_current(request) => self.next(albums),
                Event::Failed(request, error) if self.is_current(request) => self.on_failure(albums, error),
                Event::Started(_) | Event::Finished(_) | Event::Failed(..) => {}
            }
        }
    }

    fn is_current(&self, request: u64) -> bool {
        self.is_playing() && request == self.request
    }

    /// Skips an unreadable file. Stops if no track of the queue can be played.
    fn on_failure(&mut self, albums: &[Album], error: Error) {
        self.error = Some(error);
        self.failures += 1;
        match &mut self.queue {
            Some(queue) if error != Error::NoSoundOutput && self.failures < queue.len() => {
                queue.skip();
                self.start_current(albums);
            }
            _ => self.stop(),
        }
    }

    fn start_current(&mut self, albums: &[Album]) {
        if let Some(queue) = &self.queue {
            let (album, track) = queue.current();
            self.request += 1;
            self.send(Command::Play(self.request, albums[album].tracks[track].path.clone()));
        }
    }

    fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::tests::album;
    use std::sync::mpsc::channel;

    /// Plays the part of the sound thread.
    struct FakeSound {
        commands: Receiver<Command>,
        events: Sender<Event>,
    }

    fn audio() -> (Audio, FakeSound) {
        let (command_tx, commands) = channel();
        let (events, event_rx) = channel();
        (Audio::with_channels(command_tx, event_rx), FakeSound { commands, events })
    }

    impl FakeSound {
        /// Request number of the last track asked for.
        fn last_request(&self) -> Option<u64> {
            let request = |command| if let Command::Play(request, _) = command { Some(request) } else { None };
            self.commands.try_iter().filter_map(request).last()
        }
    }

    #[test]
    fn finished_track_moves_on_but_old_events_are_ignored() {
        let albums = [album("A", 3)];
        let (mut audio, sound) = audio();
        audio.play_album(&albums, 0, 0);
        let first = sound.last_request().unwrap();
        sound.events.send(Event::Finished(first)).unwrap();
        audio.update(&albums);
        assert_eq!(audio.queue().unwrap().current(), (0, 1));

        sound.events.send(Event::Finished(first)).unwrap();
        audio.update(&albums);
        assert_eq!(audio.queue().unwrap().current(), (0, 1));

        audio.stop();
        sound.events.send(Event::Finished(first + 1)).unwrap();
        audio.update(&albums);
        assert!(!audio.is_playing());
    }

    #[test]
    fn unreadable_files_are_skipped_then_playback_stops_if_none_is_left() {
        let albums = [album("A", 2)];
        let (mut audio, sound) = audio();
        audio.play_album(&albums, 0, 0);
        for expected in [Some((0, 1)), None] {
            sound.events.send(Event::Failed(sound.last_request().unwrap(), Error::UnreadableFile)).unwrap();
            audio.update(&albums);
            assert_eq!(audio.queue().map(Queue::current), expected);
            assert_eq!(audio.error(), Some(Error::UnreadableFile));
        }
    }

    #[test]
    fn without_a_sound_output_playback_stops_at_once() {
        let albums = [album("A", 5)];
        let (mut audio, sound) = audio();
        audio.play_shuffle(&albums);
        sound.events.send(Event::Failed(sound.last_request().unwrap(), Error::NoSoundOutput)).unwrap();
        audio.update(&albums);
        assert!(!audio.is_playing());
        assert_eq!(audio.error(), Some(Error::NoSoundOutput));
    }
}
