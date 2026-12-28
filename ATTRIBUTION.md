# Attribution

Every asset bundled with or committed to SoundCraft is listed here with its author, source and
license. `cargo xtask assets` fails CI when a tracked asset file has no row.

**Rule:** no Avid, Pro Tools, Adobe or other proprietary icons, images, sounds or presets — ever.
Assets must be original, public domain (CC0) or permissively licensed. See `AGENTS.md`.

## Icons

All UI icons (tools, transport, track buttons) are drawn procedurally in
`crates/ui-egui/src/icons.rs` by the SoundCraft contributors (MIT OR Apache-2.0). No UI icon image
files are used. The app icon (`assets/app-icon/`, the hidden sun behind a waveform, drawn as original SVG for
Atelier) is listed under Files below.

## Audio

The demo session's audio (drums, bass, pad) and its MIDI parts are synthesised in code in
`crates/engine/src/demo.rs` by the SoundCraft contributors (MIT OR Apache-2.0). No sample files
are bundled.

The CLI test `run_imports_a_midi_file_and_bounces_audible_wav` in
`apps/soundcraft-cli/tests/it/behaviour.rs` writes an original Standard MIDI File fixture at
runtime. The SoundCraft contributors encoded a single quarter-note middle C by hand in format 0
(MIT OR Apache-2.0).

## Fonts

SoundCraft ships one font file, for the web build only, and Atelier Frequency adds two for its
plugin faces (Barlow Medium and Marcellus, both OFL-1.1, unmodified). Everything else is the default fonts
shipped inside the `egui` crate (Ubuntu-Light: Ubuntu Font Licence 1.0; Hack: MIT; Noto Emoji:
OFL-1.1; emoji-icon-font: MIT) and, at runtime, the operating system's own UI fonts when available
(never redistributed).

The browser cannot reach the operating system's fonts, and egui's bundled faces carry no Han
glyphs, so a Simplified Chinese interface would draw boxes. `assets/fonts/NotoSansSC-SoundCraftSubset.ttf`
is therefore compiled into the web build alone (`crates/ui-egui/src/fonts.rs`): a subset of the
Noto Sans SC variable font, pinned at weight 400 and reduced with fontTools to the UI glyph set
(the zh-Hans catalog, GB 2312 level-1 common characters, ASCII, Latin-1 letters and the UI's
punctuation, arrows and triangles; about 1.1 MiB). It is SIL Open Font License 1.1 — see
`assets/fonts/OFL.txt`. Native builds never embed it and keep drawing with system fonts.

## Bundled egui font icons

These dependency fonts are embedded by the pinned egui font definitions; no font file is added
here. The subset uses default_fonts; the parent face uses monochrome_emoji_fonts.

| Asset | Author | Source | Licence |
|---|---|---|---|
| `epaint_default_fonts/fonts/egui-icons.ttf` | John Slegers (emoji-icon-font) | https://github.com/storytold/egui/blob/6d518fc799681571963842f95b55a6b68431b15a/crates/epaint_default_fonts/fonts/egui-icons.txt; original https://github.com/jslegers/emoji-icon-font | MIT (complete copyright and permission text in NOTICE) |
| `epaint_default_fonts/fonts/emoji-icon-font.ttf` | John Slegers | https://github.com/storytold/egui/blob/6d518fc799681571963842f95b55a6b68431b15a/crates/epaint_default_fonts/fonts/emoji-icon-font-mit-license.txt; original https://github.com/jslegers/emoji-icon-font | MIT (complete copyright and permission text in NOTICE) |

## Files

| Path | Author | Source | License |
|---|---|---|---|
| `assets/fonts/NotoSansSC-SoundCraftSubset.ttf` | Google LLC / Noto Project Authors | Noto Sans SC variable font, subset to the UI glyph set and pinned at weight 400 (generated with fontTools by `docs/i18n/tools/subset_web_font.py`) | SIL Open Font License 1.1 (`assets/fonts/OFL.txt`) |
| `assets/fonts/Barlow-Medium.ttf` | The Barlow Project Authors (Jeremy Tribby) | https://github.com/google/fonts/tree/d50d12f/ofl/barlow, unmodified | SIL Open Font License 1.1 (`assets/fonts/OFL-Barlow.txt`) |
| `assets/fonts/OFL-Barlow.txt` | The Barlow Project Authors / SIL | SIL Open Font License 1.1 text | OFL-1.1 |
| `assets/fonts/Marcellus-Regular.ttf` | Brian J. Bonislawsky DBA Astigmatic | https://github.com/google/fonts/tree/d50d12f/ofl/marcellus, unmodified | SIL Open Font License 1.1 (`assets/fonts/OFL-Marcellus.txt`) |
| `assets/fonts/OFL-Marcellus.txt` | Brian J. Bonislawsky / SIL | SIL Open Font License 1.1 text | OFL-1.1 |
| `assets/fonts/OFL.txt` | Noto Project Authors / SIL | SIL Open Font License 1.1 text | OFL-1.1 |
| `assets/app-icon/icon.svg` | Aetherion Nation, for Atelier | original: the hidden sun behind a waveform, drawn as SVG (`assets/app-icon/README.md`) | MIT OR Apache-2.0 |
| `packaging/macos/dmg/` (all files) | Atelier Frequency contributors (Aetherion Nation); layout and `generate.py` by @XusBadia (upstream) | original (Atelier Frequency's DMG window background, written by `atelier-background.py` from the app icon with text outlined from Archivo and Geist Mono, OFL-1.1; and the Finder layout; see `packaging/macos/dmg/README.md`) | MIT OR Apache-2.0 |
| `assets/app-icon/soundcraft-1024.png` | Aetherion Nation, for Atelier | original, rendered from `icon.svg` with cairosvg and Pillow | MIT OR Apache-2.0 |
| `assets/app-icon/soundcraft-macos-512.png` | Aetherion Nation, for Atelier | original, rendered from `icon.svg` with cairosvg and Pillow | MIT OR Apache-2.0 |
| `assets/app-icon/soundcraft.icns` | Aetherion Nation, for Atelier | original, rendered from `icon.svg` with cairosvg and Pillow | MIT OR Apache-2.0 |
| `assets/app-icon/soundcraft.ico` | Aetherion Nation, for Atelier | original, rendered from `icon.svg` with cairosvg and Pillow | MIT OR Apache-2.0 |
| `assets/app-icon/hicolor/` | Aetherion Nation, for Atelier | original, rendered from `icon.svg` with cairosvg and Pillow (16–512 px PNGs and the scalable SVG) | MIT OR Apache-2.0 |
| `assets/app-icon/soundcraft-nightly.png` | Aetherion Nation, for Atelier | original: a copy of the matching stable Atelier Frequency render (no separate Nightly art) | MIT OR Apache-2.0 |
| `assets/app-icon/soundcraft-nightly-macos-512.png` | Aetherion Nation, for Atelier | original: a copy of the matching stable Atelier Frequency render (no separate Nightly art) | MIT OR Apache-2.0 |
| `assets/app-icon/soundcraft-nightly.icns` | Aetherion Nation, for Atelier | original: a copy of the matching stable Atelier Frequency render (no separate Nightly art) | MIT OR Apache-2.0 |
| `assets/app-icon/soundcraft-nightly.ico` | Aetherion Nation, for Atelier | original: a copy of the matching stable Atelier Frequency render (no separate Nightly art) | MIT OR Apache-2.0 |
| `docs/images/` | SoundCraft contributors | screenshots of SoundCraft rendered from the synthesised demo session | MIT OR Apache-2.0 |

## Code

CleanQ, the 24-band dynamic EQ (`crates/dsp/src/plugins/cleanq.rs`, `crates/dsp/src/plugins/cleanq/`,
`crates/ui-egui/src/panels/cleanq_editor.rs` and `crates/ui-egui/src/panels/cleanq_editor/`), is
@s0lidr0ck's own work. They wrote it in their own repository, s0lidr0ck/FreeDAWm (at `fbe3471`), and
contribute it here under Apache-2.0 OR MIT. It is not taken from another product.

## FreeBSD audio

The FreeBSD build uses [Storytold’s CPAL 0.18.2 fork](https://github.com/storytold/cpal/tree/46a1628163deed5c3304e042897cf061df6e6ab1) (Apache-2.0) with the [pulseaudio 0.3.2 client](https://crates.io/crates/pulseaudio/0.3.2) (MIT). Its licence is in `NOTICE`.

## Audio thread priority

Linux builds use [thread-priority 3.1.1](https://crates.io/crates/thread-priority/3.1.1) by Victor Polevoy (MIT) to ask for realtime priority. Its licence is in `NOTICE`.
