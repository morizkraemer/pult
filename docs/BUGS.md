# Bug hunt, 7 Dec 2026

Found by driving the built UI in a browser (Playwright) against `pultd` with
the standard show, plus reading the engine and UI code. Status: **fixed**
(on main), **open** (logged, not fixed yet), **question** (needs a decision).

## Round 1

| # | Area | Bug | Repro | Status |
|---|------|-----|-------|--------|
| 1 | UI ↔ engine | Delete / Label of a group, preset, phaser or sequence hit the wrong object (or none): the request `id` overwrote the edit's own `id`. | `Store Group 9 "Test"`, then `Label Group 9 "X"` → "unknown pool item 31". `Delete Preset 4.20` → "unknown preset 34". | fixed: edits with an `id` go nested in `edit_batch` (engine.svelte.ts) |
| 2 | Playback | Storing or deleting a cue before the running cue moved the playback to another cue, changing the stage output. Playbacks hold cue indexes. | Goto Cue 3, then `Store Cue 1.5` → playback now says cue 2.5. | fixed: `EngineState::follow_cues` keeps the cue number after every show change and Oops |
| 3 | Command line | `Delete Cue 2.5` deleted cue 2 (numbers were read as integers). | `Delete Cue 2.5 Sequence 1` | fixed; `Delete Cue 2 Thru 4` now takes every cue in between |
| 4 | Command line | `Store Sequence 1 Cue 7` ignored the cue number and stored the next cue. | as written | fixed |
| 5 | Command line | `Goto Sequence 1 Cue 2` was refused ("Goto Cue <n>"). | as written | fixed |
| 6 | Command line | `Store Cue` with no number was refused; MA3 stores the next cue. | `Executor 1`, `Store Cue` | fixed |
| 7 | Playbacks | Untouched faders showed 0 though the engine runs them at full (FX speed at 50 %). | open View 2 on a fresh start | fixed (executors.ts) |
| 8 | Encoder bar | Only the first 6 attributes of a feature group had encoders; the rest could not be reached (Viper Beam: Quadray control, Wash effect …). | Group 1, Beam | fixed: tap the lit feature group again for the next six ("Beam 2/3") |
| 9 | Encoder bar | Attributes nothing was playing showed "–" instead of the fixture's default. | Group 1, Gobo | fixed |
| 10 | Command keys | Clear with text on the command line cleared the programmer, not the line. | type `Fixture 3`, tap Clear | fixed: first Clear empties the line, as on MA3 |
| 11 | Command line | A bare preset number was the engine's internal id: `Store Preset 5` with Color up made a second 4.5 next to Magenta; `Preset 3` applied whatever had id 3. | Color feature group, `Store Preset 5` | fixed: a bare number is in the current feature group's pool (Color: 4.5), same as tapping the tile |
| 12 | Show files | Oops after loading a show brought back the previous show while the header showed the loaded version. | Load a show, Oops | fixed: loading clears Oops |
| 13 | Selection | Removing fixtures from a selected group duplicated fixture entries in the selection sources. | `Fixture 1 Thru 10 - 3`, `Fixture 1 + 3`, `Group 1 - 2` | fixed |
