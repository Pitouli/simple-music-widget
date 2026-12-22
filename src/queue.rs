//! Play queue: an album on repeat, or every track in random order. No sound here.

use crate::library::Album;
use rand::Rng;
use rand::seq::SliceRandom;

/// A track, as (index of the album, index of the track in the album).
pub type TrackRef = (usize, usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Album,
    Shuffle,
}

/// Never empty.
#[derive(Debug)]
pub struct Queue {
    mode: Mode,
    tracks: Vec<TrackRef>,
    position: usize,
}

impl Queue {
    /// An album from track `start` on. `None` if the album is empty.
    pub fn album(albums: &[Album], album: usize, start: usize) -> Option<Self> {
        let tracks: Vec<_> = (0..albums.get(album)?.tracks.len()).map(|track| (album, track)).collect();
        let position = start.min(tracks.len().checked_sub(1)?);
        Some(Self { mode: Mode::Album, tracks, position })
    }

    /// Every track, shuffled. `None` if there is no music.
    pub fn shuffled(albums: &[Album], rng: &mut impl Rng) -> Option<Self> {
        let mut tracks: Vec<_> =
            albums.iter().enumerate().flat_map(|(a, album)| (0..album.tracks.len()).map(move |t| (a, t))).collect();
        tracks.shuffle(rng);
        (!tracks.is_empty()).then_some(Self { mode: Mode::Shuffle, tracks, position: 0 })
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn len(&self) -> usize {
        self.tracks.len()
    }

    pub fn current(&self) -> TrackRef {
        self.tracks[self.position]
    }

    /// Next track. At the end, an album starts over and a shuffled queue is drawn again.
    pub fn advance(&mut self, rng: &mut impl Rng) {
        self.position += 1;
        if self.position < self.tracks.len() {
            return;
        }
        self.position = 0;
        if self.mode == Mode::Shuffle {
            let last = self.tracks[self.tracks.len() - 1];
            self.tracks.shuffle(rng);
            // Do not play the same track twice in a row.
            if self.tracks.len() > 1 && self.tracks[0] == last {
                self.tracks.swap(0, 1);
            }
        }
    }

    /// Next track in the same order, whatever the mode: to get past an unreadable file.
    pub fn skip(&mut self) {
        self.position = (self.position + 1) % self.tracks.len();
    }

    /// Previous track; the last one when at the start.
    pub fn go_back(&mut self) {
        self.position = self.position.checked_sub(1).unwrap_or(self.tracks.len() - 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::tests::album;

    fn rng() -> impl Rng {
        use rand::SeedableRng;
        rand::rngs::StdRng::seed_from_u64(7)
    }

    #[test]
    fn album_starts_where_asked_and_loops() {
        let albums = [album("A", 2), album("B", 3)];
        let mut queue = Queue::album(&albums, 1, 1).unwrap();
        let mut played = vec![queue.current()];
        for _ in 0..3 {
            queue.advance(&mut rng());
            played.push(queue.current());
        }
        assert_eq!(played, [(1, 1), (1, 2), (1, 0), (1, 1)]);
    }

    #[test]
    fn going_back_from_the_first_track_plays_the_last_one() {
        let mut queue = Queue::album(&[album("A", 3)], 0, 0).unwrap();
        queue.go_back();
        assert_eq!(queue.current(), (0, 2));
        queue.go_back();
        assert_eq!(queue.current(), (0, 1));
    }

    #[test]
    fn shuffle_plays_every_track_once_per_round_and_never_twice_in_a_row() {
        let albums = [album("A", 2), album("B", 1)];
        let mut rng = rng();
        let mut queue = Queue::shuffled(&albums, &mut rng).unwrap();
        let mut previous = None;
        for _ in 0..50 {
            let mut round = Vec::new();
            for _ in 0..3 {
                assert_ne!(previous, Some(queue.current()));
                previous = Some(queue.current());
                round.push(queue.current());
                queue.advance(&mut rng);
            }
            round.sort();
            assert_eq!(round, [(0, 0), (0, 1), (1, 0)]);
        }
    }

    #[test]
    fn skipping_visits_every_track_even_when_shuffled() {
        let mut queue = Queue::shuffled(&[album("A", 5)], &mut rng()).unwrap();
        queue.skip();
        let mut visited: Vec<_> = (0..5)
            .map(|_| {
                queue.skip();
                queue.current()
            })
            .collect();
        visited.sort();
        assert_eq!(visited, [(0, 0), (0, 1), (0, 2), (0, 3), (0, 4)]);
    }

    #[test]
    fn a_single_track_repeats() {
        let mut rng = rng();
        let mut queue = Queue::shuffled(&[album("A", 1)], &mut rng).unwrap();
        queue.advance(&mut rng);
        assert_eq!(queue.current(), (0, 0));
    }

    #[test]
    fn nothing_to_play_gives_no_queue() {
        assert!(Queue::shuffled(&[], &mut rng()).is_none());
        assert!(Queue::shuffled(&[album("A", 0)], &mut rng()).is_none());
        assert!(Queue::album(&[album("A", 0)], 0, 0).is_none());
        assert!(Queue::album(&[], 0, 0).is_none());
    }
}
