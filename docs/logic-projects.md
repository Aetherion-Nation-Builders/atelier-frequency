# Opening Logic Pro projects

**File › Open Session** (or dropping the project on the window, `soundcraft-cli run --in`, `session.open`) takes a `.logicx`
package and opens it as a new session. The project is only read: its recordings are played from where they are, and the
session has no file until **Save** asks for one.

| From the project | In the session |
|---|---|
| Sample rate, tempo and time signature changes, markers | The same |
| Audio tracks, in order, with their names | Mono or stereo, by what the track puts out |
| Audio regions: place, start in the file, length, fade lengths, mute | Clips. Where regions overlap, the one that starts later plays, and the one before it is cut there |
| Faders, pan, mute, sends, buses, Auxes, the stereo output | The same. Balance on a stereo track is its two pans, which is close and not the same |
| Audio Units, in order, with their settings | The same plugin, when it is installed. A project's settings are handed to it as they are |
| Volume and pan automation | Lanes. Volume follows the fader's own scale between two points |
| The take or comp that plays in a take folder | Clips |

A mono track gets a **Gain** plugin of 3 dB in its last slot. Logic Pro plays a mono track in the centre at full level on
both sides and this mixer plays it 3 dB lower, so without it the vocals would sit 3 dB under a stereo beat. It is there and
not on the fader so that the fader reads what it did.

## What is left out, and said

The report is in the session's comments, which the **Metadata Inspector** shows once the project is open; each track's own
part is in its comments. `session.open` returns it as `report`.

- Logic Pro's own plugins (Channel EQ, Compressor, Pitch Correction, Echo and the rest). They only run in Logic Pro. An Aux
  that is left without its effect is muted, as it would play the dry sends a second time.
- MIDI regions and software instrument tracks.
- Automation of anything but volume and pan.
- Not read yet, so not reported track by track: solo, region gain, loops, plugin bypass, the curve of a fade, and automation
  of the stereo output. The report says so every time.

Take folders are read as the format notes describe them. None of the projects this was checked against has one, so the
report asks for a look at where their clips are.

## Where it is

- `crates/interchange/src/logic.rs` reads the project data into a plain description, with every read checked.
- `crates/engine/src/io/logic.rs` finds the audio and builds the session.
- `load_session` and `install_session` in `crates/engine/src/io/session.rs` call it for a path that ends in `.logicx`.
- `crates/engine/tests/it/logic_project.rs` makes its own projects, field by field. No project of Logic Pro's or of anyone's
  music is in this repository, and none may be added.

The format has no public specification. The reader is written from the notes published under the MIT licence as
`PROJECTDATA_FORMAT.md` in <https://github.com/jonkubis/LogicProFormatWriter>, with what they leave open measured in eight
projects saved by Logic Pro X 10.4: the fader's scale, pan, mute, the buses of sends and Auxes, which strip belongs to
which track, the mute of a region, and the automation of volume and pan. Those were compared with the pictures Logic Pro
keeps of its own window, and one song with its own bounce. Projects of later versions have the same layout in the notes and
haven't been tried here. The code is ours.
