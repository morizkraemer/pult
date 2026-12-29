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

## Round 2

| # | Area | Bug | Repro | Status |
|---|------|-----|-------|--------|
| 14 | Playback | Off on a paused sequence never finished: the release fade froze with the pause, so the look stayed on stage. | Go, Pause, Off (sequence with an off fade) | fixed: Off resumes first |
| 15 | Playback | Go during an Off fade carried on to the next cue instead of starting the sequence again. | Go, Go, Off, Go before the fade ends | fixed: starts from the first cue |
| 16 | Playback | Renumbering the running cue (renumber_cue) would have moved the playback to whatever cue took its place. | renumber cue 3 to 0.5 while it runs | fixed with #2 |
| 17 | Windows | A window drawn smaller than its minimum was added at that size (a 3 × 2 phaser editor). | draw 3 × 2 cells, add Phaser editor | fixed: grows to its minimum where there is room |
| 18 | Sequence sheet | Preset lines showed the internal id ("Preset 21 White") instead of the address (4.1). | View 2, Main | fixed |
| 19 | Fixture sheet | Rows followed the order fixtures were added, not their ids. | add a fixture with a low id in Patch | fixed: sorted by id |
| 20 | Views | Deleting a view only cleared this screen's buttons; other screens kept a button to the deleted view. | screen 2 button on View 4, `Delete View 4` from screen 1 | fixed |
| 21 | Command line | `Label Group 3 Front wash` without quotes was refused; after tapping a tile and typing a name on the ABC keyboard this is the natural input. | as written | fixed |

## Open, not fixed

| # | Area | Note |
|---|------|------|
| 22 | Fixture library | OFL import brought in "Reserved for future use 1–5" and other no-function channels as attributes (encoders, sheet columns). **Fixed**: channels whose capabilities are all NoFunction get no attribute; the bundled Viper type is cleaned too (shows saved before keep their copy). |
| 23 | Fixture library | Search and download could not be tested from the cloud sandbox: GitHub's API answered 403 there. Needs a try on the Mac. |
| 24 | Fixture sheet | Attributes nothing plays on showed blank. **Fixed**: the channel default shows greyed, as on MA3. |
| 25 | Executors | `Store Cue 5` with no executor selected is refused. On MA3 there is always a selected executor (default: the first). | fixed (cue editing thread): falls back to executor 1.1 |
| 26 | Executors | Keys on master executors: Select stayed enabled though the engine ignores keys on masters. **Fixed**: all keys on masters are greyed. |
| 27 | Phaser editor | Not reviewed: the phaser editor thread is redesigning it. |

## Reviews of other threads' merges

| # | Thread / commit | Bug | Status |
|---|------|-----|--------|
| 28 | Phaser editor (969c24e, 13a409f) | Reviewed: tap runs the phaser, Phaser layer runs the current phaser on the selection. No bugs found. | ok |
| 29 | Playback depth (ee5eddb) | Move in black moved fixtures that another sequence had lit: "dark" was judged on the MIB sequence's own output, and a later-triggered MIB sequence won LTP on position. Visible move on stage. | fixed: MIB prep values are applied after all playbacks merge, only where the fixture's Dimmer is 0 (test `move_in_black_leaves_fixtures_lit_by_another_sequence_alone`) |
| 30 | Playback depth (9878666) + my #26 | Keys on master executors were all greyed, which also greyed the new Learn key on FX speed masters. | fixed: Learn stays usable on FX speed masters |
| 31 | Playback depth | Reviewed crossfade, rate (incl. pause), priority, Solo, speed masters: no other bugs found. Release (off fade) is not rate-scaled by design. | ok |
| 32 | Cue editing (205caf0, aa965c8) | Verified: `Store Cue 9` with no executor selected stores into executor 1.1's sequence. My round-1 command line repros still pass after the merges. | ok |
| 33 | Layout / MAtricks / macros / rights (4a03f98) | Reviewed rights (loopback always Full, checked before library and slow commands), every new window opens without console errors. Unquoted labels starting with Full, Zero, At or T mis-parsed (their known gap). | fixed: only Thru / + / - followed by a number still extend the object |
| 34 | Controller mapping (67798cf) | Builds need ALSA headers on Linux (`libasound2-dev`) because of MIDI; a cloud or Linux build fails without them. Mac is unaffected. pultd starts fine without a MIDI device (logs "MIDI unavailable"). | noted |
| 35 | Multi-instance (f7a9f36 …) | Engine and UI tests pass; standard show is now 10 Showtec Sunstrip Active. | ok |

## From the MA3 audit (show-stoppers)

| # | Area | Bug | Repro | Status |
|---|------|-----|-------|--------|
| 36 | Playback | Go (or Back, Goto, a Follow) during a fade jumped: the next cue faded from the previous cue's *end* values, not from where the fade was. | tracking seq: cue 1 Pan 0, cue 2 Pan 1 (4 s), cue 3 Pan 0 (4 s); Go, Go, Go 1 s later → Pan jumped 0.25 → ~1 | fixed: a starting cue fades from the sequence's live output (`Playback.from_values`, runtime only) |
| 37 | Playback | An LTP value new to a sequence snapped in, even with a fade, when another sequence already had the fixture somewhere else. | seq 81 Pan 0, seq 82 Pan 1 (4 s): Go 81, Go 82 → Pan at 1 at once | fixed: it fades from the value other sequences show on stage. Intensity still merges HTP. With nothing else on it, it still snaps (no programmer source) |

## Review: render cache + autosave (engine thread, b1cc82a, 1035e73, c429004)

| # | Bug | Status |
|---|-----|--------|
| 38 | Autosave was skipped on restart when it was based on an older version than the latest saved one, even when that older version had been loaded on purpose and edited: `load_show` v1 (v2 exists), edit, crash → Pult came back on v2 and the edits were gone. | fixed: an autosave written after the latest version file is restored; only a version saved *after* the autosave wins |
| 39 | A Save changes only version and dirty, which the autosave did not compare, so the file kept the old base until something else changed. | fixed |
| 40 | Reviewed the render cache: invalidated on every show change (incl. Oops, Load Show, restore) before any cue can start; Go/Back/Follow fade tests (#36, #37) pass through the cached path. Tried crash + restart with a running cue, programmer and grand master: all back. Show JSON for 1500 fixtures serialises in ~1.5 ms, so the autosave does not stall output. | ok |

## Review: show safety (engine thread, 1bd84d1)

| # | Bug | Status |
|---|-----|--------|
| 41 | The send thread and the render thread ran two free 44 Hz clocks started at the same instant, so sends raced renders: when a send lands just before a publish it sends the previous frame again and skips one (a 23 ms hitch in slow fades). | fixed: the send thread phase-locks half a period after each publish; measured 22.72 ms ± 0.23 between frames |
| 42 | `add_fixtures` with a start address over 512 silently patched to address 1 of the next universe (the new wrap rule). | fixed: start address must be 1-512 |
| 43 | Reviewed panic recovery (command undo, poison-safe lock, render watchdog, poisoned render cache recovers via `into_inner`), `check_numbers` (no other fields use fade/delay/seconds/length; UI layout JSON has none), `sanitize`. `Show::sanitize` had taken over `validate`'s doc comment. | doc fixed; rest ok |

## Review: richer fixture model (7163cab, 0cb0efd, 82c4d98)

| # | Bug | Status |
|---|-----|--------|
| 44 | Colour conversion onto a fixture that mixes and also has a colour wheel (the Viper: CMY + wheel) set only C/M/Y. A wheel slot tracked from an earlier cue stayed in and tinted the converted colour. | fixed: the wheel goes to its Open (white) slot as well, in the engine and in the UI mirror |
| 45 | Reviewed the bundled Viper ranges (sorted, inside 0-1, cover the channel), `range_at`, Pan/Tilt degrees, preset swatches, and the programmer attributes for converted presets. | ok |

## Reviewer check 2 (18:19): commits after 64acd1b

| # | Bug | Status |
|---|-----|--------|
| 46 | `unknown_interface_falls_back_and_reports` failed now and then: since show safety, the send thread writes stats after sending, so the test read them before they were there. Test-only race; the console's stats are fine. | fixed: the test waits for the stats |
| 47 | Phaser On stop, per-fixture fade/delay, MAtricks spread (c2e1df1, 398f1a0): Fade layer fans 0 → n s across Group 1, Store Cue writes it per fixture, every window opens without console errors, the command-line repros pass. | ok |

## Reviewer check 3 (19:23): programming depth (c04d03a … bd8d9ac)

| # | Note | Status |
|---|------|--------|
| 48 | Release, Invert, `Fade 0 Thru 2`, store filter, track sheet, Block: engine and UI tests pass, and the command line stores what it should (`Fixture 2 Release` → a Release line, Invert takes the rest of the fixtures, the fan lands per fixture). `Block` on a non-tracking sequence is refused with a clear message. A released LTP value holds through the cue's fade, then goes to default (no fade to default); fine for now. | ok |

## Review: MA3 tracking (d4a5caa) and executor pages (e76b899)

| # | Bug | Status |
|---|-----|--------|
| 49 | Per-attribute LTP orders (`Playback.key_order`) are runtime only, so a crash restore re-sent every tracked value: after A cue 1 Pan 0 → B Pan 1 → A Go cue 2 (Pan tracks, stays 1 from B), the restored show put Pan back to 0. The look changed on stage after recovery. | fixed: the autosave carries `runtime` (per-key LTP orders and fade sources); test `autosave_keeps_per_attribute_ltp`. A mid-fade restore now also continues from the live fade source |
| 50 | Reviewed `fade_source` against per-attribute LTP (now fades from the LTP winner on stage), held executor keys across a page change (controller and touchscreen strips; strips are keyed by slot, so the release reaches the pressed executor), Fix and visible executors. | ok |

| # | Bug | Status |
|---|-----|--------|
| 51 | Adding many fixtures in the Patch view (Add panel, or typing an address for a selection) still ran past 512 instead of continuing on the next universe: the engine's `add_fixtures` wrapped since #42, but the Patch view computes addresses itself and does not use it. The suggested address was also empty when the whole batch did not fit in one universe. | fixed: one helper (`backToBack` in ui/src/lib/patch.ts) for Add, the selection's patch field and `Fixture … Patch` on the command line; the suggestion falls back to the first free address for one fixture. Tests in patch.test.ts |

## Mouse drags stuck to the cursor (8 Dec)

| # | Bug | Status |
|---|-----|--------|
| 52 | With the mouse, dragging a fader or encoder and letting go outside its window (or outside the browser) could leave the control glued to the cursor: the drag only ended on a `pointerup` at the control, so when the browser dropped the pointer capture or the window lost focus, the drag never ended and plain hovering over the control kept moving it. Same pattern in the phaser editor's curve points, layout view drags and window move/resize. | fixed: one shared helper `startDrag` (ui/src/lib/drag.ts) captures the pointer and ends the drag on pointerup, pointercancel, lostpointercapture, window blur, or a mouse move with no button held. Faders, encoders (masters, executors, encoder bar), phaser editor, layout view and window move/resize all use it; each drag follows one pointer id, so several faders still move at once on touch. Tests in drag.test.ts; checked in Chromium: the old build moved a released fader 90 → 60 on hover, the new one stays put, two-finger drag on two faders still works |

| # | Bug | Status |
|---|-----|--------|
| 52 | Moriz: Sunstrips selected, tapping Dimmer preset Full did nothing. Reproduced when the selection is still on the command line (`Group 1` or `Fixture 1 Thru 10` typed or keyed, no Please): the tap makes `Group 1 Preset 1.1`, which only selected and dropped the preset, then cleared the line. On MA3 a preset after a selection applies it (implicit At). With the group tapped first it worked. | fixed: a preset right after a selection is applied (commandline.ts); test in commandline.test.ts. Other reasons the stage would not change are not bugs: Blind, Freeze, a group master or the grand master at 0 (all restored by the autosave) |

## Selection hunt (Moriz, 8 Dec: "groups selecting and deselecting fixtures")

| # | Bug | Repro | Status |
|---|-----|-------|--------|
| 53 | Tapping a cell row (1.3) of a selected Sunstrip in the fixture sheet did nothing visible: the cell was *added* (its fixture already covered it), never taken out. `- Fixture 1.3` did nothing either. | Group 1, tap row 1.3 | fixed: a cell of a selected fixture counts as selected; taking it out turns that fixture into its other cells (and dissolves the group, as removing a fixture does) |
| 54 | A preset or phaser did not count as "a value given", so the next group or fixture was added to the old selection instead of starting a new one (MA3). `Group 2, Full, Group 3, Half` set group 2 to Half too. | as written | fixed: presets and phasers start a fresh selection next time, like hand values |
| 55 | After a value, tapping a fixture row (Toggle) still worked on the old selection: it added, or took out, a fixture instead of starting a new selection. | Group 1, Full, tap fixture 3 | fixed: a tap after a value starts a new selection with that fixture; `-` still works on the old one |
| 56 | Command line dropped every selection object after the first: `Group 1 - Fixture 3` kept fixture 3, `Group 1 + Fixture 4` did not add 4. A leading `- Fixture 3` *added* fixture 3 instead of taking it out. | as written | fixed: the sign before an object belongs to it; all fixture/group objects in a line are applied in order |
| 57 | Checked, matches MA3, left as is: tapping a selected group again does nothing; a second group tile adds to the first; selecting fixtures by number never lights a group tile; a group that loses a fixture turns into loose fixtures (tile goes dark); Invert works inside the selected groups. | | ok |
| 58 | MAtricks Blocks set *after* a phaser was applied did nothing: the phaser kept its old spread (each of the 100 lamps its own phase). With Blocks set first it worked (4 lamps share a phase). | All lamps, run Dimmer wave, then Blocks 4 | fixed: changing MAtricks re-spreads programmer phasers on the current selection. Stored cues keep the spread they were stored with (MA3) |
| 59 | Phaser layer with nothing in the programmer picked Phaser 1 "Dimmer wave" and ran it, so +, − and the encoders edited the stored Wave (used by cues). There was no way to start a new phaser from the encoder bar, and a full Clear did not change that. | Clear ×3, select, Phaser layer, + | fixed: with no phaser in the programmer the Phaser layer starts a new phaser (next free pool number, two-step wave on the feature group) on the selection; a phaser picked on purpose (pool tile, ◀ ▶) still runs as before; a full Clear forgets the picked phaser |

## Small-window review (6b637d5 responsive windows, 23e6352 drag helper; tested with touch emulation)

| # | Bug | Repro | Status |
|---|-----|-------|--------|
| 60 | Playbacks at 2 grid rows (about 230 px): ◀ ▶, B.O. and the Grand LCD filled the master column, the Grand master fader was a sliver with its knob over the resize corner. | Playbacks window 3x2 with more executors than fit | fixed: below 300 px the master column drops the LCD (just "Grand") and shrinks B.O. and ◀ ▶ |
| 61 | Cue sheet `+N` then hid its `−` button off the right edge (the table scrolls sideways), so getting back to fewer columns needed a sideways scroll. The edit pop-up also ignored Escape. | Cue sheet 4x3, tap +3 | fixed: the `+N`/`−` header cell sticks to the right edge; Escape closes the pop-up |
| 62 | Checked, ok: all windows at 3x2, 5x3, 8x5 without overflow; Playbacks ◀ ▶ shift and range label; touch drags on the Grand master and executor faders, including lifting the finger outside the window (no stuck fader); Cue sheet small Edit cue pop-up with tabs; Encoder bar menus; Command keys short names. | | ok |
| 63 | Fixture sheet twitched while a phaser ran: columns were sized by their content, so as live values changed (0 ↔ 100) the column widths moved every frame. | All lamps, Phaser with Width 1% | fixed: fixed column widths (FID, Name, Fade/Delay, phaser columns, 72 px per attribute) and tabular numbers in every table |

## Swipey commands review (1e8b22e)

| # | Bug | Repro | Status |
|---|-----|-------|--------|
| 64 | Move Group/Sequence n At m left runtime state on the old number: the selected group dropped out of the selection, and a running sequence kept playing under a number that no longer existed (its executor showed it off and could not stop it). Oops of a Move had the same problem the other way. | Group 1 selected, Go sequence 1, `Move Sequence 1 At 30`, `Move Group 1 At 30` | fixed: selection, programmer lines, running playbacks, swap, preview and phaser start times follow the move; Oops moves them back |
| 65 | `Copy Preset 1.1 At 1.9` and `Move Preset 1.9 At 1.12` were refused: the target was read as the number 1.9 (and 1.10 would have been 1.1). | as written | fixed: `At pool.n` is read as text |
| 66 | After sliding to Delete or Label, the command line echo kept saying "Delete Group 3 · let go to run" behind the pop-up. | hold a group tile, slide to Delete | fixed: keys that open a pop-up clear the echo |
| 67 | Checked, ok (touch emulation): hold 400 ms opens the keys, slide to Move + tap an empty tile moves the group; hold and let go in the middle does nothing (no stray tap select); Delete asks first; Copy/Move refuse taken slots; Copy/Move sequence takes the executor along on Move. | | ok |

## Phaser speed (Moriz, 8 Dec: "changing the speed while a phaser is running is buggy")

| # | Bug | Repro | Status |
|---|-----|-------|--------|
| 68 | Changing a running phaser's speed made it jump: its position was engine time × speed, so every change (Speed encoder / BPM, FX speed master fader, Learn, MIDI fader) moved it to a different point of the cycle, and turning the encoder scrubbed it back and forth. | Run a phaser, turn Speed | fixed: each phaser keeps its cycle position at its last speed change (EngineState.phaser_clocks, rebased after every command and controller move), so it carries on smoothly at the new speed, as on MA3 |

## Recipe editor review (b365a4e engine, 4979441 UI)

| # | Bug | Repro | Status |
|---|-----|-------|--------|
| 69 | The Edit line pop-up opened low in the middle of the screen, right over the Groups and Presets pools that View 4 added for it, so "tap a box, then a pool tile" needed the pop-up dragged away first. | View 4, Edit line, Selection | fixed: it opens at the top, over the cue sheet; dragging still works and is remembered |
| 70 | Edit line header showed "◀ Line 0" on the first line; Cook line stayed enabled on a line that is no longer a recipe (did nothing). | | fixed |
| 71 | Checked, ok: line MAtricks and fade/delay fans resolve live (Rust and the UI Result strip use the same slot maths); Blocks stepper, Selection by group tile tap; Cook Cue / Cook Sequence (groups become fixtures, presets become values, phaser lines keep the phaser); Cook of a missing cue refused; compact pop-up tabs at medium size. Note: View 4's new pools only show on screens whose views were never saved (saved shows keep their own View 4). | | ok |

## Phaser presets review (6e9003b)

| # | Bug | Repro | Status |
|---|-----|-------|--------|
| 72 | Restarting on an autosave written before phasers became presets: the show's phasers moved into presets, but a phaser running in the programmer came back as an empty phaser (no steps), so it silently stopped. | Old pultd: Group 1, Phaser 3; restart with the new pultd | fixed: autosaved programmer lines follow their phaser into the new preset (test with a real old autosave in tests/data) |
| 73 | Checked, ok: old cue lines run the migrated presets (sequence 2 kept running); Phaser layer starts a programmer-only phaser (no pool or preset entry); `Store Preset 1.20` stores it with the ∿ mark; `Edit Preset 1.20` opens it in the step bar after a full Clear; tests (speed clock per line, accel/decel, recipe) pass. | | ok |
| 74 | Checked, ok (3285044 phaser depth): on 4 MAC Vipers the Position layer + Phaser starts a relative 20 BPM circle (4 steps, 90° apart, radius 0.1, Speed shows 20 BPM · 12 s); `Attribute "Pan" At 30` moves the circle's centre; FX speed fader flipped 0.2 ↔ 1 every 120 ms gives smooth motion; Stomp stops the circle and holds Pan 70 / Tilt centre; an autosave from the phaser-pool days loads with timing converted (Measure 1, widths 0.5) and its programmer phaser running. | | ok |

## Phaser bug hunt (Moriz, 8 Dec: "find bugs and problems in the phaser … why is that handle so small?")

| # | Bug | Repro | Status |
|---|-----|-------|--------|
| 75 | 2D pad: the handles of the selected point were 4 px dots (the point is 7), and a handle at Accel / Decel -100 % (the default of every new point) sat under its point, invisible; on a two-point phaser both handles sat on top of each other. | Position, Phaser, tap a point | fixed: handles are 7 px with a solid line and a bigger touch area; a handle at rest shows as a dashed stub towards the next / previous point that can be pulled out; overlapping handles sit side by side |
| 76 | A proportional handle stopped at -100 % / 200 % and no longer followed the finger (it could only move inside the box between the point and the next one). | drag a handle past the next point, or backwards | fixed: dragged past that range the handle turns Free on that axis and stays under the finger |
| 77 | The third row of tool chips (Width) was cut off under the pad; with Tools ▾ open more was lost. | View 3 Phaser | fixed: the pad takes the height the tool rows leave (measured) |
| 78 | A Free handle could swing the curve and the handle itself off the pad (the zoom only looked at the points). | pull a handle far out on a relative phaser | fixed: the pad zooms to points, curve and the selected handles |
| 79 | Curve view: dragging a step up or down also moved it in time (it jumped to the pointer's x), and any sideways drag removed the rest of a narrow pulse (the last step was stretched to the end of the measure). | Dimmer phaser, Width 25 %, drag step 2 | fixed: time only changes after 10 px sideways, from where the step was; the motion ends where it did |
| 80 | Curve view steps table showed the step's general Accel / Decel, not the one of the shown attribute (a circle's Pan showed -100 % where it is 57 %). | circle, Curve | fixed |
| 81 | Add attribute while the Rel layer is shown wrote relative swings (±10 %) into the absolute layer; Remove attribute did not remove one that lives in the relative layer, nor its curves; Reset in the Rel layer of an absolute phaser wrote -10 % / +10 % as absolute values and kept NShot / Direction / shape / per-attribute speeds. | | fixed |
| 82 | BASE VALUE went by the layer the editor showed, so the first tap could do nothing; it shifted values by a flat 50 % and ignored the relative layer and Free handles. | Rel button, then BASE VALUE | fixed: goes by what the phaser holds; the shape swings around its middle (relative) or around where the fixtures point (absolute) |
| 83 | Rotate and Forms read the old curve with Size applied: with Size 50 % every Rotate halved the shape. A Form on a phaser linked to a shape got its new curves overwritten by the shape. | Size 50 %, Rotate 90 | fixed: read without Size; a Form unlinks the shape |
| 84 | Accel / Decel encoders in 2D only turned one axis. | circle, turn Accel | fixed: both axes turn, each keeps its own value |
| 85 | Engine: a static value (or Stomp) on some fixtures of a phaser split the line in two but both halves kept the same phaser id; the editor (which edits by id) then wrote one over the other and the stripped attribute came back. | circle on 2 fixtures, select one, set Pan | fixed: the split-off half gets its own id and keeps its clock |
| 86 | Engine: a new phaser removed every phaser on the selection that shared an attribute with it, whole (a dimmer wave killed the Pan/Tilt of a Pan/Tilt + Dimmer phaser). | | fixed: the old phaser only gives up the shared attributes |
| 87 | Engine: a phaser that was stopping (fade out / finish cycle) forgot when it had started: a finished NShot ran again during its fade-out, and a Sync off phaser jumped to the shared clock. | NShot 1, wait, Clear | fixed: the ending phaser keeps its start time |
| 88 | Engine: NShot with a phase spread started every fixture mid-cycle and stopped them all at once mid-movement. | NShot 1, Phase 0 → 360 | changed (my reading, the MA3 manual does not say): every fixture runs its own N cycles from step 1, one after another in the order of the looping phaser, waiting on step 1 until its turn |
| 89 | Engine: steps that fill the cycle could add up a hair short of 1 in f32, leaving a one-value "rest" at the very end where intensity went to 0. | 3 steps of 1/3 beat | fixed |
| 90 | A phaser that tracks through cues counts NShot and Sync off from the start of the current cue, so it starts over on every Go. Needs the start time of the cue the line came from (playbacks only keep the current cue's). | | fixed: a playback keeps when each phaser line started in real time (Playback.starts); tracked lines the cue doesn't change keep their start, lines the cue stores start with it, Goto / Assert send everything again. Tests in takeover.rs |
| 91 | The editor's preview dots and bars looped and did not show NShot; the PHASE settings tile only edited "to"; the hint text in the editor's header was cut off. | NShot 2 on a wave, large editor | fixed: the preview counts each fixture's cycles from the phaser's start and then lets go (or stays), as the output does, and follows Sync off; a phaser that is not called still loops. PHASE has a from and a to field. The hint sits in the attribute row and wraps |
| 92 | Layout view: a lasso over more than one row picked fixtures column by column (a sideways drag over 1-4 / 5-8 selected 1 5 2 6 3 7 4 8), so MAtricks fans and the selection grid came out interleaved. | lasso two rows of 4 | fixed: the lasso reads row after row (column after column for a mostly vertical drag) in the drag direction; fixtures within 0.75 units count as one row |
| 93 | Layout view: a lasso always made one row in the selection grid; MA3's default Selection Mode "2D Grid" keeps the layout's rows and columns. | lasso two rows of 4, look at the Selection grid | fixed: new window setting "Lasso into selection grid": 2D grid (default, as MA3) or Linearize (one row). A 2D lasso added to a selection goes below its rows; a one-row lasso leaves the engine grid empty so phasers keep their own Blocks/Wings |
| 94 | Layout view, Edit: dragging a fixture refitted the plan under the finger, so the fixture ran away from the pointer and the whole plan jumped while dragging towards an edge. | Edit, drag a fixture to the edge | fixed: the plan keeps its zoom until the drag ends |
| 95 | Layout view: outside Edit, a drag that started on a fixture did nothing (no lasso), so a packed plan with no empty space could not be lassoed. | drag from fixture 9 over 10 | fixed: it lassoes, starting at that fixture |
| 96 | Layout view: Add selection, Row, Grid and Circle used only the current Next/Prev step of the selection. | select 1-8, Interleave 2, Next, Circle | fixed: they use the whole selection in selection order (board 9) |
| 97 | Layout view, small window: the Edit row squeezed every button until the labels were cut off ("d selec", "emov"). | window 4 x 3 | fixed: at small size Add / Remove / Row stay, Grid, Circle, Rename and Delete fold into ⋯ (board 15C rule) |
| 98 | Layout view title said "Layout 1 Layout 1" for a new layout. | + New | fixed: the default name is not repeated |
| 99 | Zoom / pan built in #113. Was: no zoom / pan on the plan (board 9 has ZOOM, LABELS, SIZE, BACKGROUND settings, not built), so a big rig at small window size gives tiny fixtures. The Selection grid and Layout view show the Next/Interleave step (inactive fixtures dimmed) but not MA3's "MAtricks Transformation" (cells moved by Blocks/Groups/Wings). | | built: zoom / pan in #113, the MAtricks view in #100 |
| 100 | New (Moriz asked, board 21A/21B): the Selection grid's "MAtricks view" (MA3 MAtricks Transformation, window setting, on) draws cells where MAtricks put them: columns = fan position, a row per wing / group, blocks share a box. The Layout view's "MAtricks" button shows each selected fixture's wing / group colour and, at large size, its fan number. | Wings 2 or Blocks 2 on 1-8 | built |
| 101 | New (engine): MA3 grid cursor with Move Grid Cursor Append X / New Line / None; groups store their selection grid and keep its shape when selected; Down / Up go into the selected fixtures' cells (each widens inside its grid cell) and back. UI built in #102. | | built |
| 102 | New (Moriz OK'd boards 22A/22B): Selection grid window on a zoomable plan. Blue cursor cell (tap an empty cell to move it; Append X / New Line / None keys, keyword `Grid x / y`, `Grid "New Line"`); tap a box = only its Next step (Off + tap or `Off Fixture n` takes it out); Setup drags boxes (swap on drop); pinch / wheel zoom, drag pan, Fit; centre lines (M, L), outline and legend (L); Down / Up keys and keywords. L: all keys inline when the window is wide, else extras in ⋯; M: Columns, Down/Up, Fit, Setup + ⋯; S: ⋯ only (pop-up over the plan, cursor mode as one cycling key). | | built |
| 103 | Selection grid: after Down on 4 Sunstrips with a gap, the 70-column grid ran off both sides because Fit stopped at 20 % zoom. | Down | fixed: Fit zooms down to 4 % so everything fits |
| 104 | Selection grid, large window: the extra keys (Transpose, From layout, One row, MAtricks view) wrapped onto a second row. | 12 x 7 window | fixed: inline only from 1160 px wide, else in ⋯ |
| 105 | New (Moriz OK'd board A2): MA3 programmer steps. A value is step 1; › on the step bar and a value there makes that attribute a phaser (steps hold values per fixture, so a fan in step 2 stays a fan). Step Swipey (insert, copy, move, delete, keep only 1, All), hold Step + tap presets (one step per preset), layers Relative/Speed/Phase/Accel/Decel/Transition/Width/GridPos on the normal encoders, Sync, Readout, Link Values. The bar's Phaser key opens the editor instead of making a circle. | | built |
| 106 | Changed with 105: a value at step 1 on an attribute that a programmer phaser moves now edits step 1 of that phaser (MA3), it no longer stomps it. Stomp, or a static preset at step 1, makes it static. Relative-only phasers (a circle) still run on top of a static value. | | by design |
| 107 | (pultd) each WebSocket client's loop waits on every send, so a client that reads the 25 Hz snapshots slowly also gets its command replies late (seen in headless Chrome while the fixture sheet was slow: taps waited until the page closed). Fix idea: a writer task per client that drops snapshots when the socket is busy and always sends replies. | slow tablet | fixed: a task per screen does all the sending, replies first, so commands run at once; snapshots are latest-only and at most two are on the way until the page says it took them in (`seen`; other clients: until they answer a ping), so a slow screen skips old ones. Tests a_busy_page_gets_no_backlog, a_slow_screen_still_gets_its_taps_through |
| 108 | The phaser editor's selected step was linked to the encoder bar's step bar for the programmer's own phasers only. | Call a phaser preset, press › on the encoder bar | fixed: called presets too, and taking the current step out of a pick moves the bar. Old snapshots no longer pull the editor back. On the new empty step ("3 / 2") the editor picks no step. A phaser on fixtures that are not selected keeps its own step |
| 109 | Layout view, Edit: a released fixture flashed back to its old spot until the engine's copy came back, and a second move made before that was saved over the old layout, so the first fixture snapped back for good. | drag two fixtures quickly (250 ms latency) | fixed: the window shows what it wrote until the engine's layouts match (3 s fallback); saves build on that copy |
| 110 | Layout view: the plan refitted on every drop (view shifted), and a dragged fixture jumped in 0.5 steps. | Edit drag | fixed: the view only grows when a fixture lands outside it (refits on another layout, Add, Remove, Arrange); fixtures follow the pointer and snap on release |
| 111 | Selection grid, Setup: a dropped box could flash back to its old cell and the plan refitted after the drop. | Setup drag | fixed: the new grid shows at once until the engine's matches; the view stays (Fit refits) |
| 112 | Layout view: Circle snapped every spot to the 0.5 grid, so 9 fixtures made a lumpy circle; dragging a selected group snapped each fixture on its own and bent it again. | Fixture 11 Thru 19, Circle | fixed: circle spots are exact; a group drag snaps only the grabbed fixture and keeps the others' offsets |
| 113 | New (Moriz OK'd, "same as Selection grid"): Layout view zoom and pan. Pinch or mouse wheel zooms around the pointer, two fingers / right or middle drag / trackpad scroll pans; the Fit key (lit = Auto Fit, MA3 "Zoom to fit") goes back to fitting. A zoomed view is kept per window and layout (setting `view`). Small: "+ New" shows as "+" so Fit and Edit fit. Selection grid: trackpad scroll now pans there too, pinch zooms. | | built |
| 114 | Encoder Phase layer added the same degrees to every fixture, so fixtures in phase stayed in phase and the whole phaser only jumped in time (looked like a speed change, no chase). The readout showed only the first fixture. | Dimmer 0, ›, Dimmer 50, Phase layer, turn | fixed: the Phase encoder fans the phase over the selection (fixture k of n gets degrees × k/n, or the MAtricks Align weight when Align is on), so one full turn from 0 makes an even chase (0, 90, 180, 270 for 4); readout "0° › 270°" over the selection |
| 115 | Encoder tile step strip: with many steps (11 here, e.g. from a latched Step + preset taps) every cell got a few pixels and the values were cut to "·5". | 11 steps | fixed: the strip shows at most 4 cells, a window around the current step with "+k" for the steps left out on either side |
| 116 | After the second Clear (MA3 ClearActive) a step chaser kept running as inactive values, but the Clear key went dark, so it looked like nothing was left to clear and the lamps stayed on. The Clear and Store lights also ignored programmer phaser lines. | Dimmer chaser from steps, Clear, Clear | fixed: Clear stays lit while inactive values are on stage, phaser lines count as values; each Clear echoes ClearSelection / ClearActive ("still on stage, Clear again") / ClearAll |
| 117 | Layout view: with only Blocks set (no Groups / Wings, so no colour) a medium window showed nothing of MAtricks; the block number chip was large-only. | Blocks 2, window 8 x 5 | fixed: the X / block number shows at medium and large |

## Programmer bug hunt (Moriz, 9 Dec: "lets do big bug hunt on programmer")

Checked against MA3: values and selection, Clear, programmer steps, encoder layers, fans, presets into steps, Store, Highlight / Freeze, autosave. Verified today's fixes 114-116 (Phase fans a chase, strip of 4 cells, Clear stays lit). Tests: `crates/pult-core/tests/programmer_bughunt.rs`, pultd `encoders_turn_from_the_value_under_highlight_and_masters`; browser run against a separate pultd (Highlight + GM 50 %, step 2, Phase layer).

| # | Bug | Repro | Status |
|---|-----|-------|--------|
| 118 | Step 2 on a Next-stepped fixture, then step 2 on the whole selection: fixture 1 got a second phaser line that held step 1's value in both steps and won, so fixture 1 stopped moving. Same when a bigger selection (1, 2, 21) set step 2 after 1 + 2 had a phaser. | Fixture 1 + 2 At 0, Next, ›, At 100, All, At 50 | fixed: a fixture another line already runs the attribute on stays on that line; the new line only takes the others |
| 119 | Encoders and new step phasers took the value from the stage, after Highlight and the masters: with Highlight on, turning an untouched Dimmer jumped to 100 %; with the Grand Master at 50 % a cue's 80 % turned from 40 %; Highlight, ›, At 50 made a 100 › 50 phaser. The encoder showed the post-master value too. | Hlt, turn Dimmer | fixed: encoders, Stomp and step 1 take the value before Highlight, masters and programmer fades (`render::resolve_programming`, frame `programming`, snapshot `selection.live`) |
| 120 | Highlight on a fixture with the shutter closed stayed dark; a colour on the wheel tinted it; amber / UV stayed in the white. | Spot, Shutter 0, Hlt | fixed: Highlight also sets shutter and colour wheel to their defaults (open) and amber / UV to 0 |
| 121 | ClearActive kept the individual fades / delays (Fade / Delay layers), so the next Store wrote the old 5 s fade into the new cue. | Fade 5, Clear Clear, new value, Store | fixed: they go with the active values |
| 122 | The Phase encoder also fanned the phase of inactive phasers left running by ClearActive. | | fixed: only active phasers (the editor can still name one) |
| 123 | The Phase encoder of one attribute shifted every programmer phaser on the selection (turning the Pan phase moved a dimmer chase). | | fixed: only phasers that move that attribute |
| 124 | New (Moriz asked: "should changing the width make the phaser quicker?"). Yes in MA3 too: Width is a step's length in beats, the loop is the widths added, unless Measure is set. MA3 has Measure as an encoder layer; Pult only had it in the phaser editor. | | built (Moriz OK): purple Measure layer after Phase on the encoder bar (reads "2 beats (widths)" until set; Moriz: no "2.72 beats", then "quarters is good, maybe 8ths on fine": steps in quarter beats, eighths in Fine, a sixteenth of a turn per step), engine `nudge_layer` `measure` |
| 125 | After a new selection the step bar stayed on the step it was on (e.g. 2 / 1), so the first value on the new fixtures made a phaser. The MA3 manual does not say whether the step goes back to 1. | Fixture 1, ›, At 100, Fixture 2, At 50 | fixed (Moriz, 28 Dec): new fixtures in the selection put the step bar (and All) back to step 1. Selecting the same fixtures again or taking some out keeps the step |

## Align hunt (Moriz, 9 Dec: "find bugs in the programmer align mode")

MA3 Align modes (operate_align): Off, `/` fan, `<`, `>`, `><`, `<>`; MA2 manual: `<` highest change on the last fixture, `>` on the first, `><` on both ends, `<>` in the centre (Pult's weights match). Tests in `programmer_bughunt.rs` (Align section), commandline `Align /`.

| # | Bug | Repro | Status |
|---|-----|-------|--------|
| 126 | MA3's main Align mode `/` (fan: first fixture one way, middle still, last the other way, used to fan Pan out and in) was missing. | Align, cycle | fixed: `/` after Off in the cycle, MAtricks window (6 tiles), command `Align /`; its preview bars show fixtures that move the other way in blue |
| 127 | Align with one fixture (Next / Prev stepping): `/` moved it the wrong way. | Align /, Next, turn | fixed: one active fixture always takes the whole turn |
| 128 | The Phase encoder did nothing on one fixture, so MA3's Next, turn Phase, Next, turn Phase could not set phases one by one. | Next, Phase layer, turn | fixed: one active fixture takes the whole turn (changes 114's "one fixture has no spread") |
| 129 | With Align on, the encoder tile showed only the first fixture: under `<` it never moved while the others did, and the finger preview moved it by the full turn anyway. | Align <, turn Dimmer | fixed: fanned values show "40 › 60" (first › last); with Align on the tile has no finger preview |
| 130 | Align transitions Linear / Sinus / Slow / Fast (MA3 AlignTransition), and Align turning off when another attribute is turned. Both built (Linked values count as one attribute), with keys in the Align bar (window, under the Selection grid, hold Align on the encoder bar). | | fixed |
| 131 | Fast phasers looked uneven (Moriz, 10 Dec: 0 → 100 snap with a decay at 400 BPM). Output runs at 44 Hz (the DMX limit), so a peak narrower than a 23 ms frame was sampled at a different point each cycle: peaks came out at 67, 74, 82, 89, 98 % repeating every 1.5 s. | 2-step Dim phaser, step 2 at 1 %, 400 BPM | fixed: each frame shows a peak or dip the cycle passed since the last frame (`phaser::catch_extreme`, `EngineState::frame_span`); every cycle now peaks at 100 %. Pulses still land on a 23 ms frame grid (at 400 BPM, 13 or 14 frames apart) |
| 118 | MAtricks on a 2D selection grid (e.g. after a lasso: 2 columns x 4 rows) count grid lines, not fixtures, so Blocks 4 on 8 fixtures made one block (every badge 1) and the phaser only had 2 phase slots. Same as MA3 (X counts columns), but nothing said so. | lasso 7-14, Blocks 4 | hint: the MAtricks window says "Counting 2 columns (X), not 8 fixtures" (MAtricks tab at L/S, Grid label at M); Grid tab Y: rows makes each row one unit |
| 119 | Phase 360 (Even) and the Phase encoder fan counted fixtures, not MAtricks places: with Blocks 2 on 8 fixtures 360 gave 8 different phases instead of 4 (one per block), and a turn left the last block short. | Blocks 2, Phase encoder | fixed: both spread over the distinct fan positions (blocks share one) |
| 120 | A latched Step (tap the step number on the encoder bar) stayed on after Clear and a new selection, so later presets kept adding phaser steps (two colour presets on a group made a colour chase). | latch Step, Clear, group, 2 colour presets | fixed: a latched Step lets go on Clear (empty programmer) and when the selection changes |
| 132 | Output defaulted to 44 Hz. MA3 defaults to (and tops out at) 30 Hz; Remus QuadZooms flickered at 44, and Moriz's nodes run at 30, so they dropped one Pult frame in three (fast phasers uneven). | | fixed: pultd `--fps` defaults to 30 (Moriz, 10 Dec). Per-universe rate not built yet |
| 133 | A dimmer phaser on one executor overrode a static dimmer on another executor for the same fixtures (same priority), whichever went first: turning on the static one changed nothing. Sequence phasers were drawn on top of the merged stage value, so their absolute steps replaced every other sequence's intensity. MA3: equal priority intensity is HTP between sequences, phaser values included. | exec 2.1 Dim phaser 0-100 on Rush, exec 1.3 Dimmer Full on Rush | fixed: a sequence phaser moves only its own sequence's intensity share, then intensity merges HTP again (highest priority on the key wins, ties take the higher value). A stopped sequence's phaser fading out merges HTP over the stage too. Programmer phasers still override |
| 134 | After working on a phaser (Phaser Overall > Speed, Phaser Steps, Fade …) and Clear until empty, the encoder bar stayed on that layer, so the next turn changed speed or timing instead of values. MA3 encoder toolbar: clearing the programmer returns the layer toolbar to Values and Timings / Absolute; Phaser Overall and Phaser Steps keep their own last layer. | phaser, Phaser Overall > Speed, Clear Clear Clear | fixed: when the programmer has no active values left (ClearActive, ClearAll), the layer goes back to Absolute; the groups still remember their layer. Step bar was already back to 1 / 1 (engine resets the step on ClearActive / ClearAll) |
| 135 | Patch Apply failed with "bad command: invalid type: string \"0\", expected u16" for any changed fixture that has its own defaults (Store Default): put_fixture is an internally tagged edit, and serde could not read the cell keys of `defaults` as numbers there. Showed up when giving fixtures a DMX curve. | Store Default on a fixture, change it in Patch, Apply | fixed: `defaults` reads its cell keys as strings (model.rs cell_keys); test tests/put_fixture_json.rs |
| 136 | Pressing Storm (dimmer waves on the Pars and Bunkers, no position) made the Rushes jump: pan 0.78 to 0.72 on press, 0.78 to 0.61 on release (measured on Moriz's pultd). Every inline phaser line was clocked by "p&lt;id&gt;", and ids are programmer-local, so Kikoki's Rush circle, Kikoki's ProFx wave and Storm's Pars wave all shared clock "p1". A rate change on that key (Storm on/off) rebased the shared clock with the wrong phaser's rate, so the circle jumped to another phase. | seq 1 Rush circle id 1 + seq 3 dimmer wave id 1, Temp on seq 3 | fixed: a sequence's phaser line has its own clock "q&lt;seq&gt;:&lt;target&gt;:p&lt;id&gt;" (state::phaser_line_clock); programmer keys unchanged. Test same_phaser_id_in_two_sequences_keeps_its_own_clock |
| 137 | Arranging in Layout Setup fought back (Moriz, 13 Dec): a dragged element followed the pointer freely and jumped on release (up to a quarter unit, worse zoomed in); only the centre snapped to the ½ grid, so elements of different sizes (S/M/L, squares, rounds) could never share an edge; the dot grid showed only every second snap point; the drag dead zone was 0.3 plan units, so zoomed in an element sat still for 30+ px then leapt. | Setup, drag an S square next to an M square | fixed: snapping happens live while dragging (lib/layouts snapMove): edges meet edges and centres meet centres of other elements within 8 px (blue guide), else the nearest of left edge / centre / right edge goes on the grid; the picked block moves as one; Alt or Snap Off = free; grid dots on every snap point (sparser when dense); 5 px dead zone |
| 138 | A Tilt Form (relative phaser) and Dimmer steps on the same fixtures made two programmer phasers, so the Phaser editor showed one at a time (Moriz, 15 Dec). MA3 has one phaser in the programmer. Fixed: step-bar values join a relative phaser (phaser::to_layered), a Form joins the selection's programmer phaser, the editor opens in 1D when the phaser moves more than Pan/Tilt. | fixed (main ac8c135, 1ab06d8) |
| 139 | A Form picked in 1D went onto every ticked attribute: a Sine on Position also reshaped the Dimmer steps and gave the dimmer a relative layer. Fixed: forms go onto the encoder bar's feature group (2D forms onto Pan + Tilt), each in its own layer. | fixed (main 5877922) |
| 140 | + Point / + Step in the Phaser editor put the new point on the straight line between two points (a circle got a dent) and copied the other attributes' step (a dimmer ramp got a flat spot). Fixed: the point sits on the curve for all attributes and layers. | fixed (main 5877922) |
| 141 | Phaser editor: 2D step table Layer said Abs+Rel when only a Dimmer value was absolute; an attribute picked by a Form stuck after switching feature; with no phaser the window kept an empty black half. | fixed (main 5877922) |
| 142 | Moving the Tilt step in time in the 1D Phaser editor with Dimmer unticked moved the Dimmer step too (Moriz, 15 Dec): steps had one Width for all attributes. Fixed: MA3 Width per attribute (PhaserStep.widths, phaser::timeline_of; without a Measure an attribute's widths are scaled to the phaser's cycle). A time drag writes the ticked attributes' own widths when any attribute is unticked; all ticked = one timing again. | fixed |

## Engine bug hunt (Moriz, 19-20 Dec: "find the concepts beneath")
Tests: `crates/pult-core/tests/bughunt_engine.rs` (open ones are `#[ignore]`, run with `-- --ignored`).

| # | Bug | Test | Status |
|---|---|---|---|
| 143 | Phasers were a second pass on top of every sequence: a phaser beat a later Go and a higher priority (relative ones rode on the new value), a tracked phaser took keys back on its next Go. | f1a-d | fixed: one layering rule (render::lay_cue), phaser keys take part in LTP (resolve holder map, kept_orders) |
| 144 | In a tracking sequence a later phaser on the same keys ran on top of the earlier one; a Release in a later cue did not stop a tracked phaser. | f2a, f2b | fixed (lay_cue) |
| 145 | Off when overridden counted static values only. | f3 | fixed (held_keys) |
| 146 | Cue Only, Break and Tracking Shield compared static values only, so a phaser leaked past them. | f7a-c | fixed: protect_cue/shield compare phaser holders too, write the old value / Release, or the old phaser line back |
| 147 | Move Cue range on a running sequence turns it off; Tracking Distance and a loaded cue don't follow a renumber. | f4a-c | fixed: every cue has a stable `id` (assigned on load/edit by `Sequence::order_cues`); playback and loaded cues follow it, renumber moves Tracking Distance along |
| 148 | Programmer hand values always sit over its lines: Full after 30 % stays 30 %, and Store saves 30 %. Now the last call wins: a called preset takes its own attributes out of the hand values. Same family: Store dropped a phaser that had a value or static preset on the same attribute (circle around a Pan value stored without the circle), Release left a programmer phaser running, a static preset did not stop a phaser preset stored per type (Global), and of two presets on one attribute the older one went into step 1. | f5, f8 | fixed |
| 149 | Delete Fixtures leaves per-fixture line data (timing, phase, spread, except, phaser step values). | f6 | fixed: Show::forget_fixtures is the one place that drops a gone unit from groups, presets and every per-fixture map of a cue line (Delete Fixtures, change of mode, and once on load for older shows) |
| 150 | Sequence Rate scales the start time of Sync-off phasers, so Rate changes their speed (not Sync-on ones). | f10 | fixed with #90: phaser starts are real time, not the cue clock Rate scales |
| 151 | Unsorted or duplicate cue numbers load and validate silently. | f11 | fixed: load sorts cues and moves a duplicate number up by 0.001 (reported, no cue lost) |
| 152 | Go during a sequence's Off fade restarts it from 0 intensity (dip to dark). Flash/Temp/Back same path, untested. | f12 | fixed: a start during the Off fade (Go, Back, Goto, Flash, Temp) fades from what the sequence still shows, intensity, other values and phasers |
| 153 | Limit of #143: when a Go takes a key from another sequence's phaser, that phaser stops on it at once and the new value fades from the static value under the phaser, not from where the phaser was. | | fixed: the taking cue holds the phaser it took (Playback.taken) and lets go of it as its own value fades in, also when the other sequence goes off meanwhile |
| 154 | Selection grid layers (Z) were lost: a selection change dropped them when the boxes read as one row, groups stored only X and Y, and the GridPos encoders and Setup sent the grid back without Z. | tests/grid_cursor.rs | fixed 28 Dec |
| 155 | Off fade: a phaser on position, colour, ... keeps running at full until the Off fade ends, then jumps to what is under it (its static values and intensity do fade). | a_phaser_fades_off_with_its_sequence | fixed: phasers of a sequence fading off are laid over the running ones and fade with it, and so do its values over another sequence's phaser |
| 156 | Moving a Speed fader or knob makes a Sync off phaser jump in its cycle: its position is start × current speed, only Sync on phasers carry on from where they are. | a_speed_change_carries_on_from_where_the_phaser_is | fixed: a speed change also marks the cycles since the line's start (Sync off, NShot); fixtures with their own speed (MAtricks) follow the same mark |
| 157 | Changing a fixture ID left things behind: a running fade jumped to its end and a sequence could take the fixture back from a later one, Oops lost its selection and programmer values (after a swap they sat on the other fixture), and Layout elements kept the old number. | a_running_fade_follows_a_renumbering, latest_sequence_keeps_a_renumbered_fixture, oops_of_a_renumbering_keeps_selection_and_values, layouts_follow_a_renumbering_and_oops | fixed: one Renumber (edit.rs) moves the ids in the show, its layouts and all runtime state (playbacks, phasers and their clocks, programmer fades); Oops runs it backwards |
| 158 | The 3D window missed dimmer flashes: it took its light from the 25 Hz snapshots while the output runs at 30 Hz, so about one frame in six never got there (89 flashes on Art-Net, 74 drawn, unevenly), more on a busy screen (37 of 71). | a_3d_window_gets_every_frame, a_3d_window_gets_the_lamps_frames, feed.test.ts | fixed: pultd sends every frame to open 3D windows on their own connection (`/frames`), straight to the drawing; frames come out one per picture, and a drawing too slow for that keeps short flashes when it takes several at once |
| 159 | Strobe on the Shutter channel looked wrong in the 3D window: always 1 to 15 flashes a second, pulse and random drawn as plain strobe, flashes jumping while the speed changed, and none at all for types whose ranges aren't called strobe (TMH-X4: Min, Max) or have none (xBrick). | shutter_functions_tell_the_strobes, rig.test.ts (strobes) | fixed: the GDTF file's shutter functions say where and how fast it strobes, sent with the fixture body; each strobe runs on its own clock |
