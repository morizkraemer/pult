# 7. Cues and sequences

A **sequence** is a cue list. Each **cue** holds lines: a target (fixtures
or a group) with content (values, a preset, a phaser, or a release). Lines
that use a group or a preset stay linked: add a fixture to the group or edit
the preset, and the cue follows.

## The selected sequence

As on MA3, one sequence is **selected**. Store Cue, Goto, Delete Cue and the
other cue commands without a sequence number act on it. The *Sequence
sheet* and *Tracking sheet* follow it (unless pinned in their window
settings).

Select a sequence by:

- tapping its tile in the *Sequences* pool,
- selecting an executor that holds it (tap its label, or `Executor 1.103`),
- typing `Select Sequence 3` or just `Sequence 3`.

Before you pick one, the sequence on executor 1.1 is selected.

## Store a cue

1. Build the look in the programmer.
2. Press **Store** and tap the target, or type it:

| Typed | Result |
|-------|--------|
| `Store Cue` | Next whole cue number in the selected sequence |
| `Store Cue 5` | Cue 5 of the selected sequence |
| `Store Cue 5 "Verse"` | With a name |
| `Store Cue 2.5` | A cue between 2 and 3 |
| `Store Sequence 4 Cue 1` | Into sequence 4 (made if new) |
| **Store**, tap an executor | Next cue in the sequence on that executor. If that sequence holds only one cue, the Store options pop-up asks first (**Create second cue**, or Merge / Overwrite / Remove into that cue), as MA3 does. On an empty executor: a new sequence, assigned there |
| `Store Executor 1 /CreateSecondCue` (or `/c`) | Cue 2 without the question |
| **Store**, tap a row in the *Sequence sheet* | Into that cue |
| `Store Cue 5 /color /position` | Only those feature groups (filter) |
| `Store Cue 5 /cueonly` | The change doesn't track into cue 6 |

A new cue has fade 0, trigger Go. With an empty programmer, Store makes an
empty cue (and its sequence, if new), as MA3 does; a cue that exists is left
alone.

### Store into a cue that exists: Store options

Without an option, storing into an existing cue opens the **Store options**
pop-up:

| Option | Typed | What it does |
|--------|-------|--------------|
| **Merge** | `/merge` | Adds the programmer to the cue. A value is changed in place when no later line of the cue sets it; otherwise it goes in as a new last line, so the programmer wins. |
| **Overwrite** | `/overwrite` | The cue holds only the programmer from now on. |
| **Remove** | `/remove` | Takes every attribute the programmer holds *out of* the cue (the values themselves don't matter, only which fixtures and attributes). Also cuts them out of preset and group lines; the rest of a line stays. |
| **Create second cue** | `/CreateSecondCue`, `/c` | Only when you Store onto an executor (or `Store Sequence n` without a cue number) whose sequence holds one cue: stores the next whole cue. Merge, Overwrite or Remove picked there is remembered for that sequence (until reload), so the next Store onto it does the same without asking; `/c` still makes cue 2. |
| **Cancel** | | Stores nothing. |
| Release | `/release` | Not in the pop-up: typed, or set as the Store settings default. Strips what the programmer holds from the cue like Remove, and stores release values instead, so those attributes stop tracking in. |

The pop-up also has **Cue only**, **Skip tracked** (tracking sequences only)
and the feature **Filter** chips.

### Store settings

Hold **Store** for a second to set what every Store does
without options, per screen. The pop-up has a section for every store, one for
cues and one for presets:

| Setting | Choices |
|---------|---------|
| Source | Programmer, or Output: what the lamps show now, masters included, as fixed values, for the selected fixtures or for all when none are selected. Remove and Release still go by the programmer |
| If not empty | Ask (the pop-up), Merge, Overwrite, Remove, Release |
| Cue Only | Off (tracking), On |
| Shield tracked values | Off, ↑0, >0 (MA3 Tracking Shield: storing into an earlier cue doesn't change later cues' intensity from or above zero) |
| Skip tracked values | Off, On (Pult, from dot2: values that already track in unchanged are not stored again) |
| Preset Mode | Selective, Global, Universal ([chapter 5](05-presets.md)) |
| Link presets | On (MA3 calls it Embedded: values from called presets [stay linked](05-presets.md#presets-that-take-values-from-others)), Off (they become the preset's own) |
| MAtricks | On (a preset keeps the MAtricks it was made with), Off |

**Save prefs / Load prefs** keep them.

## Update

`Update` writes the programmer into the current cue of running sequences.
`Update Cue 3` updates cue 3 of the selected sequence; `Update Sequence 2`
its current cue. A value is changed where it is stored: a tracked value is
updated in the cue it comes from, a value inside a group line stays in the
group line. Values the cue doesn't hold yet are not added (use Store /merge
for that).

## Edit Cue (blind edit)

`Edit Cue 3`, or **Edit** then a tap on cue 3 in the *Sequence sheet*:

1. Cue 3's lines are loaded into the programmer.
2. **Blind** goes on and **Preview** shows cue 3, so the stage keeps what it
   was doing.
3. Change values; `Store` (nothing else typed) stores back into cue 3. Choose
   **Overwrite** in the pop-up to make the cue exactly the programmer,
   **Merge** to add.
4. Storing through the pop-up, or **End blind edit** (yellow, in the Sequence
   sheet's cue list header while an edit runs), leaves the edit: programmer
   cleared, Blind and Preview off. (If your Store settings answer the pop-up
   for you, press **End blind edit** yourself.)

Edit Cue keeps your fixture selection.

## Cue timing

Each cue has **Fade**, **Delay** and a **Trigger**:

- **Go**: waits for Go.
- **Follow**: starts when the previous cue's fade ends.
- **Wait n**: starts n seconds after the previous cue started.

Everything fades from what the stage shows when the cue starts. A colour,
position or beam value that nothing else holds fades from the fixture's
current look (its default) when the fixture is lit, so a colour-only bump
on a lit fixture takes the cue fade. On a dark fixture it snaps, as nobody
sees it.

### Split in/out fade (MA3 0/5)

A cue can fade intensity going *down* differently from everything else:

- **In fade**: intensity going up, and every other attribute.
- **Out fade**: intensity going down.

Type them with a slash:

| Typed | In | Out |
|-------|----|-----|
| `Cue 3 CueFade 0/5` | 0 s (snap up) | 5 s down |
| `Cue 3 CueFade 2/` | 2 s | unchanged |
| `Cue 3 CueFade /5` | unchanged | 5 s |
| `Cue 3 CueFade 7` | 7 s | 7 s (linked) |
| `Cue 3 CueDelay 0/2` | delay 0 | delay 2 s for intensity going down |

`Cue 3 Fade 0/5` and `Cue 3 Time 0/5` work too. In the *Sequence sheet* the
calculator has a `/` key, and the sheet shows **In Fade, Out Fade, In Delay,
Out Delay** columns (Out is dim while linked to In; in a narrow window In
shows `0/5`). Fixtures fading out keep their colour until the out fade ends.

### Individual fades per fixture

The encoder bar's **Fade** and **Delay** layers, or `Fade 0 Thru 3`, give the
selected fixtures their own times; Store writes them into the cue line. A
delay fanned across fixtures makes the cue ripple in. A line's own time wins
over the cue's in and out times.

## Tracking

A sequence with **Tracking** on is an MA3 tracking list: a cue only stores
what changes, and everything else tracks in from earlier cues.

New sequences start with Tracking on, as on MA3. Turn it off in the Cue
sheet's Sequence settings (or `Set Sequence 2 Property Tracking Off`) for a
list where each cue holds its whole look.

- LTP is per attribute: a Go sends only what the cue stores or changes, so
  tracked values don't take fixtures back from a sequence started since.
  Goto, starting a sequence, and cues with Assert send everything.
- **Cue only** (`/cueonly`): the next cue gets back what it had before, so
  the change doesn't track on.
- **Block** (`Block Cue 5`): the cue restates every tracked value as its own.
  **Unblock** removes values that only repeat what tracks in.
- **Release** values stop a value tracking.

The *Tracking sheet* shows, per fixture and attribute, each cue's value and
where it comes from: set here, tracked, or released.

### Cue tracking settings

In tracking sequences the Sequence sheet's **Cue settings** have three more tiles,
and the cue list has matching columns (tap a selected cue's cell again to
change it). Settings apply to every selected cue.

| Setting | Values | Meaning |
|---------|--------|---------|
| **Assert** | None, Assert, X-Assert | On a Go into this cue, tracked values are sent again, so they take back fixtures another sequence has taken. Assert uses the timing of the cue that stored them, X-Assert this cue's timing. |
| **Release** | No, Yes | Nothing tracks into this cue; it starts clean. |
| **Break** | None, All, or feature groups | Storing into an earlier cue never changes what this cue shows for those feature groups. |

From the command line (MA3 Set): `Set Cue 3 Property "Assert" "X-Assert"`,
`Set Cue 1 Thru 4 Property Release Yes`, `Set Cue 5 Property Break "Position
+ Color"` (or `All`, `None`). The word Property may be left out. These are
refused on a sequence that doesn't track.

Not built: Tracking distance has no button or keyword yet.

## Sequence sheet

The *Sequence sheet* window (MA3's name; Pult called the editing version
*Sequence sheet* until December 2026) shows the selected sequence:

- The cue list with In/Out fade and delay, trigger, name. Under the cues:
  - the **Off** row (MA3's OffCue): its Fade is the sequence's off fade, its
    Trig is empty (turn off only with **Off**), **Follow** (turn off when the
    last cue has finished) or **Wait** n s (turn off n s after the last cue
    started). Tap the cell to change it.
  - **+ Add cue**: stores the programmer as a new cue after the last one (an
    empty programmer makes an empty cue). **+ Add cue** and the two add
    halves under the lines take two taps: the first turns the row green ("Tap again to add"), the
    second adds. A tap anywhere else, or 4 s, cancels.
- **Lines** of the selected cue (recipes): target, content, own timing. Tap a
  line to open it in the line editor; drag a line onto another to move it;
  The row under the lines has two halves. **+ Empty line** adds an empty line
  and opens its **Selection** list, then **Values**, whatever is in the
  programmer. **+ From programmer** adds the programmer as new lines at the
  end; the lines already there stay as they are. It is grey while the
  programmer is empty, and while the cue is open with **Edit** (the programmer
  then holds the cue itself). Recipe cells pick from a dropdown in place, as in
  MA3's recipe sheet.
  A line's **Fade** and **Delay** cells show per-fixture times too. Typing a
  time replaces them; clearing the cell (Please on nothing, or the **Cue
  time** key in the calculator) makes the line follow the cue's time again.
- **Cue settings** of the selected cue: Trigger, Fade, Delay, Label, Trig
  time, Note, and in tracking sequences Assert, Release, Break, Block /
  Unblock.
- **Content** of the selected cue (MA3 Content sheet): fixtures down,
  attributes across under their feature groups. Bright values are stored in
  this cue, dim ones track in from earlier cues, orange *Rel* is a release.
  Preset values show the preset's name in cyan. **Show tracked** off shows
  only what the cue itself stores. Tap a value to see where it comes from
  (cue, line, preset); **Show line** jumps to that line in **Lines**.
  Ctrl/Cmd-tap adds values, Shift-tap selects a block. Tap a selected value
  again (or **Edit**) for the calculator: a number, a preset, **Release**,
  **Remove** (the cue's own value goes, what tracks in shows), **Block**
  (store what tracks in) or **Extract** (a preset value becomes a plain
  value). A number is written into the line that holds the value, so the
  cue keeps its lines. **Cue only** (tracking sequences) keeps the next cue
  as it was. Values set by the line selected in **Lines** are marked.
- Title bar, right: **Values** shows or hides the panel on the right (same
  as the window setting). **Settings** above the cue list opens the [sequence settings](#sequence-settings)
  pop-up.

There are no button rows. As in MA3 you press the command key, then tap: 
**Store**, **Update**, **Edit** (blind edit), **Copy**, **Move**, **Delete**,
**Label**, **Cook** then a tap on a cue row work on that cue; **Delete** or
**Cook** then a tap on a line works on that line.

The selected cue is shared: every Sequence sheet of that sequence and the
Tracking sheet (yellow column; tap a cue number there to select it) show
the same cue.

With several cues selected, a value you change goes to all of them (one
Oops). Line edits too: changing, deleting or cooking line 2 does the same to
line 2 of every selected cue (cues with fewer lines are left alone). Tap a selected cue's number, its name (or any cell that can't be edited) to keep
only that cue selected. To rename all selected cues, right-click a name (or
tap the **Label** tile): when their names differ the field starts empty
(**Mixed**) and only what you type goes to all of them. Leaving a name field
without changing it stores nothing.

The cue list sits on the left, the **Values** panel on the right (like MA3's
Content sheet with its cue list). The panel shows the selected cue as
**Lines**, **Content** or **Cue settings**; the cue's number and name sit on the left; on the right the double button
**Lines | Content** switches between the two, and **Cue settings** opens
the settings and, tapped again, goes back. Content's
**Cue only** and **Tracked** sit in its bottom bar, next to **Edit** and
**Show line**.
The cue list shows all its columns and scrolls sideways; the cue number
stays pinned on the left. With **Values** hidden it takes the whole width. Drag the divider between list and panel to share the width your way;
the window keeps it. Double-click it to go back to 36 %. On a narrow window
the panel slides over the list; the cue numbers stay visible on the left.

A line's **Fade** or **Delay** cell opens the calculator on the first tap, so
you can time several lines one after the other.

Window settings:

| Setting | Choices |
|---------|---------|
| Shows | Selected sequence, or one fixed sequence |
| Panels | Cue list and Values · Cue list and Values without Cue settings · Cue list only (playback) |
| Values | Show it · Hide it (also the **Values** key in the title bar) |
| Selected cue | Selected (tap a cue) · Last Go (each Go selects the cue it went to, MA3 LastGo) |
| Rows | Big (touch) · Normal |
| Tap a selected cue again | Edit the tapped cell · Go to the cue (live) |
| Follow current cue | Auto · Off |

*Cue list only* with *Go to the cue* is the calm playback list of View 2
(Playback) and View 5 (Tracking): tap a cue to select it, tap it again to go
there. Views stored with the old *Sequence sheet* or *Sequence sheet* windows open
as these two versions automatically.


> **Differs from MA3:** MA3 shows recipe lines under the cue list (Show
> Recipes) and cue settings as columns only. Pult adds the Lines and Cue
> settings panels under the list. MA3's separate *Recipe Editor* window
> edits programmer parts before storing, not stored cues; Pult has no such
> window.

## Recipes and Cook

Every cue line is a recipe (target + content + MAtricks + timing) and, like
MA3, it is **cooked** when stored: the cue keeps the fixtures the group had
then and, for a preset line, which attributes the preset gave. Preset
*values* stay linked: edit a preset and every cue using it follows.

A line's MAtricks count along the selection grid its group was stored with
(columns, rows, layers), else along the group's order. The cue keeps that grid
too; cues stored before 28 Dec 2026 keep playing in the group's order until you
update them.

Lines are layers: a later line wins over an earlier one for the attributes
both set. That holds for phasers too: a static line after a phaser line (in
the same cue, or in a later cue the phaser tracks into) takes over those
attributes, and the phaser stops there while it keeps running on the rest.
A later phaser on the same attributes replaces the earlier one, and a Release
stops a tracked phaser too. Cue Only, Break and Tracking Shield keep phasers
where they were, like values.

When you change an ingredient so that a cooked line no longer matches its
recipe (fixtures added to or removed from a group, the group's selection grid
changed under a line with MAtricks, attributes added to or
removed from a preset, a fixture re-patched to another type), the screen that
made the change asks **Update cues?** (changes made in an editor: once, when it
closes):

- **Update all**: every listed cue follows the change.
- **Choose…**: tick the cues that follow; **Update n**.
- **Keep** (or Escape): the cues stay as stored.

Kept cues are marked out of date with an amber **!** in the Sequence sheet (cue
number, the line, and the sequence header with **Update all**) and an amber
corner on the sequence's tile in the Sequences pool. Other screens show only
the markers, never the question. Deleted fixtures drop out of cues without
asking; preset value edits never ask (the link is live).

Taking one value out of a preset line (Store /Remove, a Store filter, a
phaser step taking it over) takes out only that fixture and attribute; the
rest of the line keeps its preset link, as in MA3.

`Cook Cue 3` (or `Cook Sequence 2`) still freezes recipe lines into fixed
per-fixture values.

> **Differs from MA3:** MA3 leaves recipe cues out of date silently until you
> Cook; Pult asks on the screen that made the change and marks what you keep.

## Sequence settings

Set in the sequence settings pop-up (**Settings** above the *Sequence sheet*'s
cue list, a tap on the Off row's name, or **Settings** in the sequence editor,
`Edit Sequence 2`, which opens on the cues) or in
[executor settings](08-executors-and-pages.md#executor-settings). In the
pop-up each setting is one cell with its value in large letters, lit when on; tap
it to switch or to change the value.

| Setting | Meaning |
|---------|---------|
| Tracking | See above. |
| Wrap around | Go after the last cue goes to the first. |
| Priority | Lowest, Low, Normal, High, Highest. See [priority](08-executors-and-pages.md#priority). |
| Auto start | Raising the fader from 0 starts the sequence. |
| Off at zero | Pulling the fader to 0 turns it off. |
| Off fade | How long **Off** takes to fade the sequence out: dimmers fade down, every other attribute fades back to what is underneath (another sequence, else the default). A second Off during the fade cuts it. |
| Off after last cue | The Off row's trigger is Follow (or Wait): the sequence turns itself off after the last cue. Turns Wrap around off, and Wrap around turns it off (MA3 rule). |
| Restart | MA3 Restart Mode: where Go, Flash, Temp or the fader start the sequence after Off. **First cue** (default), **Current cue** (where it was when it went off) or **Next cue**. A loaded cue wins. |
| MIB | Move in black, below. |
| Off when overridden | The sequence turns itself off once other sequences have taken every attribute it controlled. |
| Speed master / Rate master | [Chapter 9](09-masters.md). |
| Exclusive group | [Chapter 8](08-executors-and-pages.md#exclusive-groups). |

From the command line: `Set Sequence 2 Property Tracking Off`,
`Set Sequence 8 "Priority" High`. Properties: Tracking, OffWhenOverridden,
WrapAround, Priority, MIB, AutoStart, AutoStop; On/Off, or no value to toggle.
The off fade: `Sequence 1 Cue "OffCue" CueFade 3` (the off cue by its MA3
name) or `Set Sequence 1 Property "OffFade" 3`.

### Off fade vs out fade

- **Out fade** belongs to a *cue*: how fast intensity goes down when that cue
  plays (the 5 in `0/5`).
- **Off fade** belongs to the *sequence*: how fast everything (dimmer,
  position, colour, all of it) fades back when you turn the sequence **Off**.

### MIB (move in black)

With MIB on, once a cue has finished, fixtures that are dark in it but lit in
the next cue already move to the next cue's position, colour and beam. They
don't visibly move while fading up. MIB runs as soon as the cue's fade ends.

> **Differs from MA3:** no MIB delay or MIB fade setting, no per-cue MIB
> mode, no "MIB Never" on cues.

## Playing sequences

| Typed / key | Result |
|-------------|--------|
| `Go`, **Go+** | Next cue of the selected executor (or selected sequence) |
| `Go-` | Previous cue |
| `Goto Cue 5` | Jump to cue 5 (sends everything) |
| `Load Cue 5` | Load cue 5 (MA3 Load): the next Go goes there, and a Go, Flash or Temp from off starts there. Playing the loaded cue uses it up, whichever key plays it (like MA3), and a Go or Goto always does; to bump the same cue again, set Restart to Current cue. While a Flash or Temp holds the sequence, Load plays the cue at once (Pult addition). An off executor shows `→ 5 loaded`. |
| `Off` | Turn off, over the off fade |
| `Pause` | Freeze fades and triggers; Go+ resumes |
| `Go Sequence 3`, `Go Executor 1.105` | A specific one |

## Cue and sequence housekeeping

| To | Type |
|----|------|
| Copy a cue | `Copy Cue 2 At 7` |
| Merge two cues | `Copy Cue 2 At 1 /Merge` adds cue 2's lines to cue 1 (a preset replaces one of the same kind on the same group). `/Overwrite` replaces cue 1's lines. Without an option Pult asks. Delete cue 2 afterwards if you no longer need it. |
| Copy several cues | `Copy Cue 1 Thru 4 At 11` (cues 1, 2, 4 become 11, 12, 14: spacing kept). If they would run into the next cue, the spacing shrinks by tens until they fit (11, 11.1, 11.3 when cue 12 exists). `Copy Cue 1 + 4 At 11` keeps spacing too; a reversed range or a list out of order lands on whole steps (11, 12, 13). One Oops step. |
| Copy cues to another sequence | `Copy Sequence 1 Cue 1 Thru At Sequence 2 Cue 1` (open Thru = to the last cue). `Copy Cue 3 At Sequence 2` keeps the numbers. Onto taken cues Pult asks Merge or Overwrite (or add `/Merge` / `/Overwrite`). |
| Move cues to another sequence | `Move Sequence 1 Cue 5 Thru 8 At Sequence 2 Cue 1` copies them there and deletes them here, in one Oops step. A taken target cue is an error. |
| Renumber a cue | `Move Cue 2 At 2.5` |
| Move all cues up one (make room for a new cue 1) | `Move Cue 1 Thru At 2` (one Oops step; `Move Cue 1 Thru 5 At 11` moves a range, spacing kept) |
| Delete cues | `Delete Cue 3 Thru 5` |
| Name a cue | `Label Cue 3 "Chorus"` |
| Copy a sequence | `Copy Sequence 1 At 5` (onto a used number: Merge or Overwrite) |
| Move a sequence | `Move Sequence 1 At 5` (sequences in the way shift one on) |
| Delete a sequence | `Delete Sequence 5`. If it sits on an executor or is running, a pop-up lists them and asks first (MA3); **Delete** there goes ahead. `/NoConfirmation` skips the question. |
| Name a sequence | `Label Sequence 5 "Band"` |

`Sequence 2 Cue 3` names cue 3 of sequence 2 for every command.

> **Not built yet (MA3 has):** cue parts, Release First Cue
> switch, Allow duplicates, the Kill keyword, cue commands (macros in cues),
> timecode.
