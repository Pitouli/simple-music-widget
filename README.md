# Simple Music Widget

**A very simple music player for Windows, for people who are not comfortable with computers**:
beginners, elderly people, or anyone who just wants to press a big button and hear music.

It sits on the right of the desktop, always in the same place. There is nothing to open, nothing to
search for, and nothing to close by mistake.

<p align="center">
  <img src="assets/screenshot.webp" width="600" alt="Simple Music Widget on the right side of a Windows desktop: album cards with their cover, a Play button and a track list, then the current track, large buttons for previous track, next track, volume down and volume up, and a big red Stop the music button.">
</p>

- **One big button** plays all the music in random order. The same button stops it.
- **One card per album**, with its cover and a "Play" button.
- **Large controls**: previous, next, volume down, volume up.
- **Always there**: it starts with Windows and cannot be moved, minimized or closed by accident.
- **No silent surprise**: starting the music unmutes Windows and raises a volume left at zero.
- **Offline and private**: plays your own music files. No account, no ads, no Internet connection.
- **Free and open source**, in **English and French**.

## Install it

You need Windows 10 or Windows 11.

1. Create a folder for the widget, for example `%LOCALAPPDATA%\SimpleMusicWidget`, and put
   `simple-music-widget.exe` in it. To get the exe, see [Build it](#build-it).
2. Run it once. From then on, it starts with Windows.
3. Put the albums in the `Simple Music Widget` folder, inside the Windows *Music* folder: one folder
   per album. They appear within about 20 seconds, or when the music stops.

To remove it, run `simple-music-widget.exe --uninstall`, then delete its folder.

## Prepare the music

- **Formats**: MP3, M4A (AAC or ALAC), AAC, FLAC, OGG, WAV and AIFF.
- **Albums** are grouped by their *album* tag or, without one, by folder.
- **Tracks** are sorted by track number or, without one, by file name.
- **Covers** come from an image in the album's folder (`cover.jpg`, `folder.jpg` or `front.jpg`; PNG
  and WebP work too) or from the music files. Otherwise the album gets a default cover, in a color
  of its own.

## Settings

Click the gear at the top right to choose the music folder, the width, the language (that of Windows
by default, or English if it is not available), whether the widget stays on top of other windows,
whether it starts with Windows, and the volume to use when that of Windows is at zero. The same menu
shows how much music was played over the last 7 days.

The widget follows the Windows settings for light or dark mode, accent color, transparency, display
scaling and text size.

<details>
<summary>Settings file and command line</summary>

The settings are in `simple-music-widget.json`, next to the exe, or in
`%LOCALAPPDATA%\SimpleMusicWidget` if the folder of the exe is read-only. Restart the widget after
editing the file.

| Key | Default | Meaning |
| --- | --- | --- |
| `music_dir` | `null` | Music folder, e.g. `"D:\\Music"`; `null` for the default one |
| `language` | `"auto"` | `"auto"`, `"en"` or `"fr"` |
| `always_on_top` | `false` | Stay on top of the other windows |
| `start_with_windows` | `true` | Start with the Windows session |
| `width_px` | `512` | Width in pixels, at 100 % scaling |
| `raise_zero_volume` | `true` | When the music starts, raise the Windows volume if it is at zero |
| `start_volume` | `30` | Volume to reach in that case, in percent |

The listening history is in `simple-music-widget-stats.csv`, in the same folder. It never leaves the
computer.

| Option | Effect |
| --- | --- |
| `--quit` | Closes the running widget |
| `--uninstall` | Closes the widget and removes it from the automatic start |
| `--always-on-top` | Starts on top of the other windows, and remembers it |
| `--desktop` | Starts on the desktop, behind the other windows, and remembers it |

</details>

## Good to know

- The widget stays behind the other windows. *Show desktop* (Win+D) brings it into view. If that does
  not work well on a computer, turn on *Always on top* in the settings.
- It never takes the keyboard: everything is done with the mouse.
- It is drawn with the native tools of Windows (Direct2D on DirectX 11), which old graphics cards
  support, and only paints what changes on screen.

## Build it

Install [Rust](https://rustup.rs) and the Visual Studio Build Tools (C++ workload), then:

```powershell
cargo build --release
```

The result is a single file, `target\release\simple-music-widget.exe`.

<details>
<summary>For developers</summary>

Written in Rust, with Win32, Direct2D and DirectComposition for the interface and
[rodio](https://github.com/RustAudio/rodio) for the sound.

| Path | Role |
| --- | --- |
| `src/ui/` | Interface: one file per part of the screen, plus scene, painting, texts, theme and icons |
| `src/desktop/` | Win32 code: window glued to the desktop, drawing surface, blur, Windows settings, single instance |
| `src/library.rs`, `covers.rs`, `scanner.rs` | Reading and watching the music folder |
| `src/queue.rs`, `audio.rs`, `sound.rs`, `volume.rs` | Play queue, playback, Windows volume |
| `src/i18n.rs` | Texts in every language |

- `cargo test` runs the tests; `cargo test -- --ignored` also needs a sound card.
- `cargo run --example make_assets` regenerates the icon and the default cover from the SVG files.
- `SMW_THEME=light` or `dark` forces a theme.
- To add a language, start with `src/i18n.rs`: the compiler points out the missing texts.

</details>

## License

[MIT](LICENSE). The note on the default cover comes from
[Fluent UI System Icons](https://github.com/microsoft/fluentui-system-icons), Copyright (c) 2020
Microsoft Corporation, also under the MIT license.
