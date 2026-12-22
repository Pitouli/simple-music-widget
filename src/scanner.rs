//! Background thread that reads the music folder, then watches it for changes.

use crate::library::{self, Album};
use image::RgbaImage;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

/// Time between two checks of the music folder.
const WATCH_INTERVAL: Duration = Duration::from_secs(20);

pub enum Message {
    /// The folder was read. The number identifies this version of the library.
    Albums(u64, Vec<Album>),
    /// Cover of an album (version of the library, index of the album), one by one after the
    /// albums. Albums without a cover are not mentioned.
    Cover(u64, usize, RgbaImage),
}

enum Request {
    /// Read the folder again, even if nothing seems to have changed.
    Rescan,
    /// Only send the covers again.
    Covers,
}

/// The thread ends by itself when the scanner is dropped.
pub struct Scanner {
    messages: Receiver<Message>,
    requests: Sender<Request>,
}

impl Scanner {
    /// `notify` is called after each message.
    pub fn spawn(dir: PathBuf, notify: impl Fn() + Send + 'static) -> Self {
        let (message_tx, messages) = channel();
        let (requests, request_rx) = channel();
        std::thread::spawn(move || {
            watch(dir, &request_rx, |message| {
                let sent = message_tx.send(message).is_ok();
                notify();
                sent
            })
        });
        Self { messages, requests }
    }

    pub fn try_recv(&self) -> Option<Message> {
        self.messages.try_recv().ok()
    }

    /// Reads the folder again now, even if nothing seems to have changed.
    pub fn rescan(&self) {
        let _ = self.requests.send(Request::Rescan);
    }

    /// Sends the covers of the last albums again.
    pub fn resend_covers(&self) {
        let _ = self.requests.send(Request::Covers);
    }
}

/// Runs until `send` returns `false` or the other end of `requests` is gone.
fn watch(dir: PathBuf, requests: &Receiver<Request>, send: impl Fn(Message) -> bool) {
    let mut version = 0;
    let mut known_files = None;
    let mut covers = Vec::new();
    let mut covers_wanted = false;
    loop {
        let files = library::list_audio_files(&dir);
        if known_files.as_ref() != Some(&files) {
            version += 1;
            let albums = library::build_albums(&files);
            known_files = Some(files);
            covers = albums.iter().map(|album| album.cover.clone()).collect::<Vec<_>>();
            covers_wanted = true;
            if !send(Message::Albums(version, albums)) {
                return;
            }
        }
        if std::mem::take(&mut covers_wanted) {
            for (index, cover) in covers.iter().enumerate() {
                let Some(image) = cover.load() else { continue };
                if !send(Message::Cover(version, index, image)) {
                    return;
                }
            }
        }
        match requests.recv_timeout(WATCH_INTERVAL) {
            Ok(Request::Rescan) => known_files = None,
            Ok(Request::Covers) => covers_wanted = true,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn receive(scanner: &Scanner) -> Message {
        scanner.messages.recv_timeout(Duration::from_secs(10)).expect("message from the scanner")
    }

    #[test]
    fn sends_albums_then_covers_and_rescans_on_request() {
        let dir = tempfile::tempdir().unwrap();
        for album in ["A", "B"] {
            std::fs::create_dir(dir.path().join(album)).unwrap();
            std::fs::write(dir.path().join(album).join("song.mp3"), "").unwrap();
        }
        image::RgbImage::new(20, 10).save(dir.path().join("B").join("cover.png")).unwrap();

        let scanner = Scanner::spawn(dir.path().to_path_buf(), || {});
        for expected_version in [1, 2] {
            let Message::Albums(version, albums) = receive(&scanner) else { panic!("albums come first") };
            assert_eq!((version, albums.len()), (expected_version, 2));
            let Message::Cover(version, index, image) = receive(&scanner) else { panic!("then the covers") };
            assert_eq!((version, index, image.dimensions()), (expected_version, 1, (20, 10)));
            scanner.resend_covers();
            assert!(matches!(receive(&scanner), Message::Cover(v, 1, _) if v == expected_version));
            scanner.rescan();
        }
    }
}
