# The brand layer

Atelier Frequency is SoundCraft with a different name on the door. We keep the change small on
purpose: upstream lands many changes a day, and every file we touch is a file that can conflict
when we pull them in. The rename is a plain rename of the English strings a person reads; the UI
catalogs are keyed by those English strings (see Translations below).

**Renamed (what a person sees):** the window title, the app menu, the About box and its links,
the session file type name in open and save dialogs, the browser page title, Windows file
properties, installer and package names and vendor, and where settings live
(`~/Library/Application Support/Atelier Frequency` on macOS, `Atelier Frequency` under
`%APPDATA%` on Windows).

**Not renamed (machine names):** crate names (`soundcraft-*`), the binaries (`soundcraft`,
`soundcraft-cli`), command ids, the `ai.storyteller.soundcraft` app id and icon file names in
packaging, the `.scraft` session format, the log target names, environment variables, and the
docs under `docs/`. These change only when we decide to stop tracking upstream, in one
deliberate pass.

## Where the name lives

| Place | File |
|---|---|
| Window title, settings folder, file dialogs | `apps/soundcraft/src/main.rs` |
| macOS app menu | `apps/soundcraft/src/native_menu.rs` |
| Software updates (Help › Check for Updates): our releases, shown as Atelier Frequency | `crates/ui-egui/src/updates_ui.rs` (`UPDATE_APP`, also used by `apps/soundcraft/src/main.rs`) |
| In-window menu and About box, with the Nation links | `crates/ui-egui/src/menus.rs`, `crates/ui-egui/src/panels.rs` |
| Windows file properties | `apps/soundcraft/build.rs` |
| macOS bundle | `packaging/macos/Info.plist.in` (display name, copyright, microphone prompt; identifier unchanged) |
| Windows installer | `packaging/windows/soundcraft.wxs` (names, manufacturer, links; registry keys unchanged) |
| Linux desktop entry, AppStream, nfpm | `packaging/linux/ai.storyteller.soundcraft.*`, `nfpm.yaml` (names, vendor, links; ids unchanged) |
| Browser build | `apps/soundcraft-web/index.html` |
| README and NOTICE | README: our header above upstream's feature sections; NOTICE: ours on top of theirs, kept on merge by `.gitattributes` |
| App icon | `assets/app-icon/` (ours, see its README; rows in `ATTRIBUTION.md`) |

Still upstream's name, to be done in later passes: the `<software>` tag in exported MusicXML
(`crates/engine/src/score.rs`), the CLI's parity report wording, and the `docs/` manuals.

## Plugin faces

The compressor has Atelier's own face in place of upstream's parameter list: brushed-gold and dark knobs, and the app
icon's hidden sun as the gain reduction meter. It lives in `crates/ui-egui/src/panels/face.rs` and `face/` (`metal.rs`
draws, `controls.rs` edits, one file per face). Upstream's knob and `edit_param` do the work under it, unseen, so their
fixes reach the face too. On a sync keep these lines of ours and take upstream's for the rest:

| File | Ours |
|---|---|
| `crates/ui-egui/src/panels/plugins.rs` | the `face`, `ink` and `dim` lines in `plugin_windows` |
| `crates/ui-egui/src/panels.rs`, `fonts.rs` | the `face` module; `add_faces`: Barlow and Marcellus |
| `crates/mix/src/{meter,strip,lib}.rs`, `crates/ui-egui/src/{lib,app/audio,app/playback}.rs` | each insert's own gain reduction (`insert_gr`, `insert_gain_reduction_db`), for the meter |

To give another plugin a face, add it to `Face` and draw it with the same parts. If upstream gives a plugin a window of
its own that has more controls than our face, show theirs until ours has them too: a face must not hide a control.

## Renaming the product

Search the tree for the name in string literals
(`grep -rn '"[^"]*Atelier Frequency' crates apps packaging`) and change each, then the brand
catalog below.

## Translations

Upstream's catalogs (`crates/ui-egui/locales/<lang>/mod.rs`: Brazilian Portuguese, Spanish, French and Simplified Chinese) are
keyed by SoundCraft's English strings and stay untouched. Our renamed strings have their own rows
in `crates/ui-egui/locales/<lang>/brand.rs`, looked up first (`crates/ui-egui/src/localization.rs`,
one wrapper module per language). When a rebrand changes a localized string, add its row there; when upstream adds
a language, add a `brand.rs` for it, translated from meaning.
