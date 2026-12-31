# 4. Selection and the programmer

The programmer is where you build a look before storing it. It works like
MA3's: select fixtures, give them values, store.

## Select fixtures

| Typed | Result |
|-------|--------|
| `1` or `Fixture 1` | Fixture 1 (a bare number means Fixture, as on MA3) |
| `1 Thru 10` | Fixtures 1 to 10 |
| `1 + 3 + 5` | Several |
| `1 Thru 10 - 4` | 1 to 10 without 4 |
| `301.3`, `301.1 Thru 5` | Cells of fixture 301 |
| `Group 2`, `Group 1 + Group 3` | Groups |
| `Group 1 - Fixture 3` | Mix groups and fixtures |
| `Group 1 If Group 2` | Only the fixtures in both |
| `If Group 2` | Narrow the current selection |
| `Off Fixture 3` | Take fixture 3 out of the selection |

Selecting adds to the selection, as on MA3. Tap fixtures in the *Fixture
sheet* or *Layout view*, or group tiles in the *Groups* pool, to do the same.

**Next / Prev / All** step through the selection one fixture at a time (MA3
Next, Previous, Set). The encoder bar then edits only the stepped fixture.

**Up / Down** (command keys, as on MA3) go one level out of or into the
fixture structure: Down steps into the fixtures' cells (sub-fixtures), Up
goes back. **Select** types the Select keyword: `Select Executor 1.5` or
`Select Sequence 3` makes that sequence the selected one.

**Invert** selects the other fixtures of the selected groups.

A group in the selection stays a group: a preset applied to it is stored as
"group + preset". The cue is cooked with the group's fixtures at Store; when
the group changes later, Pult knows which cues use it (see [Recipes and
Cook](07-cues-and-sequences.md#recipes-and-cook)).

### Store a group

`Store Group 5 "Front"`, or **Store** then tap an empty tile in the *Groups*
pool. A group keeps the selection order and, if set, the selection grid.
With nothing selected, Store makes an empty group (MA3); a group that exists
is left alone. `Store Layout n` with nothing selected makes an empty layout.

### Edit a group

`Edit Group 5`, or hold its tile and pick **Edit**. The selection and the
programmer stay untouched.

- **In the group**, left: **List** shows the fixtures in group order; drag a row
  by its grip to move it. The places in the grid stay, the fixtures move through
  them. **Grid** shows the [selection grid](#selection-grid) stored with the
  group: drag fixtures to other places or use the tools. The editor opens on
  Grid when the group has a grid of its own.
- **All fixtures**, right, as **Tiles** or **List**: tap a fixture to add it or
  take it out, **All** does a whole fixture type.
- **Sub-fixtures** (cells) are folded under their fixture on both sides: tap the
  arrow to unfold them, **Unfold all** / **Fold all** does every fixture on the
  right. Tap a cell to add it or take it out alone; "1/2" beside a fixture says
  how many of its cells are in. A cell taken out of a whole fixture leaves the
  other cells in its place, and the fixture's own attributes (often Pan and Tilt)
  are then no longer in the group. Tapping the fixture puts it back in whole.
  Whole, it is one step in fans and phasers; single cells are a step each.
- **References** lists the cues, layouts and executors that use the group.

If cues use the group, Pult asks **Update cues?** once, when you close the
editor.

## Give values

| Typed | Result |
|-------|--------|
| `At 50` | Dimmer 50 % |
| `Full`, `At Full`, `At 0` | Dimmer full / zero |
| `At 0 Thru 100` | Dimmer fanned from 0 on the first to 100 on the last fixture |
| `Attribute "Pan" At 30` | Another attribute |
| `Group 1 Preset 4.3` or `Group 1 At Preset 4.3` | Apply a preset |
| `At Default` | The fixtures' default values |
| `Release`, `At Release` | A release value. In the programmer the attribute goes to its default; stored in a cue it stops values tracking in from earlier cues, so other playbacks or the default take over |
| `Fade 3`, `Delay 0 Thru 2` | Individual fade/delay for the selected fixtures |

Or turn the encoders, use the *Color picker*, or tap a preset tile.

The last call wins, as on MA3: a preset called after a hand value replaces it,
and a hand value after a preset replaces the preset's. A preset only touches
its own attributes, so a Pan you set stays when you call a colour.

Values in the programmer are **active** (red, will be stored) or **inactive**
(stay on stage but are not stored).

## Clear

**Clear** works in three steps, as on MA3:

1. **ClearSelection**: the selection goes; values stay active.
2. **ClearActive**: values go inactive but stay on stage, phasers keep running.
3. **ClearAll**: the programmer is empty; the stage goes back to playback.

The command line echoes which step happened. Clear stays lit while something
is left. A Clear also sends the encoder bar back to the Absolute layer.

An open pop-up goes first: each press closes the one opened last, as its **✕**
or Cancel does, before Clear touches the programmer. That covers editors,
settings, lists, the calculator, the questions Store, Copy and Delete ask, the
on-screen keyboard and Setup mode. A typed command line is emptied before an
editor closes. The Command keys pop-up, the Menu and Grid of elements stay open.

## Encoder bar

The bar's top row picks the **feature group** (Dimmer, Position, Gobo,
Color, Beam, Focus, Control; **Feature +/-** on controllers). The tiles show
that group's attributes for the selection.

**Layer groups** (MA3 encoder toolbar):

| Group | Layers |
|-------|--------|
| Values and Timings | Absolute, Relative, Fade, Delay, GridPos |
| Phaser Overall | Speed, Phase, Measure |
| Phaser Steps | Accel, Decel, Transition, Width |
| 2D Bar | position phaser shape: Move X/Y, Size, Rotate, Aspect |

Fade and Delay layers set individual times per fixture; turning fans them
across the selection.

The **step bar** (`‹ 1/1 ›  All`) is MA3's programmer steps: a value given in
step 2 or later makes a phaser. See [chapter 6](06-phasers.md).

**Readout** switches values between Natural (degrees, slot names), percent
and DMX. **RES** switches Coarse (2 % per click of a
knob; MA3 has 1 %) and Fine (0.1 %). Scrolling over an encoder moves it 1 % per
scroll event when slow, up to 8 % when quick. **Align** cycles the align modes;
hold it for all modes and transitions (see MAtricks below).

**Picker** (top right while Color is the feature group) opens the colour
picker as a pop-up.

**Lasso in lists:** drag in the *Fixture sheet* to draw a box; the fixtures it
touches are added to the selection in drag order, and rows it leaves again are
not. The box may begin in the empty space beside or below the rows. Type `-`
first to take the lassoed fixtures out instead (the same in the *Layout view*
and the *3D* window), or `-` and tap one fixture. The cue list and
**Menu > Patch** have the same lasso. On a touchscreen one finger lassoes, two
scroll.

## MAtricks

The *MAtricks* window (Encoder bar **MAtricks**, or the window pool) sets how
the selection is split up and how values, times and phasers spread across it.
As on MA3, each grid axis **X**, **Y** and **Z** has its own settings; the
**X / Y / Z** keys choose which axis columns the window shows. The result
shows in the *Selection grid* (MAtricks view).

- **Grid**: Step (Next / Prev per axis), **Block** (neighbours act as one),
  **Group** (the fan restarts every n), **Wings** (the fan mirrors n times),
  **Width** (fold the axis into rows of n; XWidth 2 = the old Interleave,
  odd / even).
- **Layers**: **Fade**, **Delay**, **Speed** (BPM) and **Phase** (degrees)
  spread From → To along an axis. Axes add up: Phase on X and Delay on Y
  work together. Phase and Speed act on running phasers; Store writes each
  fixture's value into the cue.
- **Shuffle** (a seed: same seed, same order) and **Shift** per axis.
- **Active** turns MAtricks off and on again without losing the settings.
  **Reset** clears them.

Align modes: Off, `/` (fan out from the middle: first one way, last the
other), `<` (most change on the last fixture), `>` (most on the first), `><`
(both ends), `<>` (the middle). Type `Align /`, `Align <`… or press
**Align** to cycle. Fans and Align count along X. As on MA3, Align stays on
until you turn another attribute; that one then moves evenly again.

`AlignTransition` sets the gaps between the values: **Linear** (equal),
**Sinus** (small at both ends, like a sine curve), **Slow** (small at the
beginning, growing) or **Fast** (big at the beginning, shrinking). `><` and
`<>` count from each end to the middle. The keys for both are in the *Align bar*
window, under the *Selection grid* (window setting **Align bar**), and when you
hold **Align** on the encoder bar.

**MAtricks pool**: press **Store** and tap an empty tile, or type `Store MAtricks 3`, to keep the
current settings; tap the tile or type `MAtricks 3` to call them back.
`Label MAtricks 3 "Wings"` and `Delete MAtricks 3` work as on other pools.
**Edit** and the tile, or `Edit MAtricks 3`, opens its editor: name, appearance
and the same X / Y / Z settings. It changes the stored object at once, not your
programmer; cue lines that use it follow. On an empty tile it makes a new one.

Tap a MAtricks value to open the calculator. Its Specials offer ready values
for that field: Block/Group/Wings/Width counts, Phase spreads (0 Thru 360,
180, 90, reversed, 720), Speed and Fade/Delay fans, Step All/1/Last, Shift,
New seed. A Thru value sets From and To at once.

MAtricks reset on the first Clear and on a new selection.

> **Not yet:** MA3's Invert X/Y/Z, InvertStyle, Transform Mirror and
> ShuffleMode.

## Selection grid

The *Selection grid* window shows the selection's order in two dimensions,
which MAtricks and phasers spread over: columns (**X**), rows (**Y**) and
layers (**Z**). Each fixture has a box with its number and its Next step; tap a
box to step to it. The box is filled with the fixture's live colour and
brightness, lamp by lamp for fixtures with several instances (in Blind: what
the programmer would give). Lasso in the *Layout view* sets rows and columns from the
stage layout. Pinch or the wheel zooms, two fingers pan, **Fit** (at the right
while zoomed) fits again.

**Cursor.** The blue cell is where the next selected fixture goes. Tap an empty
cell to move it, or type `Grid 0 / 2` (column / row, and `/ layer`). **Cursor**
sets where it goes after a selection: Append X, New Line or None.

**Area.** Pull the corner of the blue cell, or type `Grid 0 Thru 3 / 1 Thru 2`
(also `Grid 0/1 Thru 3/2`). The next selection fills the area row by row and
the area is used up. With more fixtures than cells, the rest go in rows below.

**Setup** arranges the boxes: tap or lasso to pick them, then drag them together
or use the X, Y and Z keys that appear at the bottom. A box in the way changes
places. The bar at the top turns into the tools (MA3 Tool Bar), which work on the
picked boxes, or on the whole selection when none is picked. A tool that would
change nothing is greyed out.

| Tool | Does |
|---|---|
| From ▾ | Takes the places from a layout or the 3D window: from above, from the front, all three axes (fills layers), or as the 3D window on this screen looks now |
| By ID, By row, By col | One line, by fixture number or read off the grid |
| Gaps | Closes empty columns, rows and layers |
| To 0 / 0 | Moves the block to the first cell |
| Left, Center, Right | Aligns every row |
| Swap, Turn L, Turn R, Flip X, Flip Y | Rows to columns, a quarter turn, mirrored |
| Halve | Column spacing ÷ 2; columns that meet share a cell, so 8 fixtures become 4 pairs, then 2 × 4, then one cell. Fixtures in one cell act as one step in fans and MAtricks |
| Double | Column spacing × 2; shared cells split again, so it takes back Halve |
| Symm. | Centers every row exactly, with wider spacing if a row needs a half column |

**Layers.** The Z keys at the right switch the layer; other layers go faint.
**3D** shows all layers at once: drag turns it, pinch or the wheel zooms.

**Cells.** **Down** puts the cells of a fixture in a row. To give a fixture type
its own arrangement, go Down, arrange the cells in Setup and press **Save for
all**, or type `GridStore`. From then on Down arranges the cells of every fixture of
that type and mode like that. Store them in one plain row to take it away.

While MAtricks move the boxes, the tools give way to two keys: **Keep these
places** makes them the real places and resets MAtricks, **Show without
MAtricks** shows the places underneath.

Groups keep the whole grid, layers included.

> **Differs from MA3:** 3D window places are taken without perspective (MA3
> "Planar"); `Grid "Perspective" Camera` is not there. Double splits shared cells
> (MA3 keeps them together).

## Layout view

The *Layout view* draws fixtures where they hang, and buttons for anything
else you want on the plan. Tap or lasso to select fixtures. Pinch or mouse
wheel zooms, two fingers or right-drag pans, **Fit** (shown while zoomed)
fits the plan. The *Layouts* pool or `Layout n` switches layouts; the window
title says which one is up. Live, the plan has the whole window and only a
small **Setup** key floats in the corner.

**Elements.** Every element is an object, a tap action and a state it lights
for:

| Object | Tap (Default) | Other actions | Lights when |
|---|---|---|---|
| Fixture | select | Nothing | selected (gold) |
| Group | select | Add to selection, Copy into…, Release (✕), Nothing | all selected (gold), some (dashed); Copy into: the target holds it |
| Preset | call on the selection | Copy into…, Nothing | with **On group**: that group wears it; Copy into: bulb while the target holds it |
| MAtricks | call | Copy into…, Nothing | Copy into: the target holds it |
| Preset on group | select the group, call the preset | Nothing | bulb lit = programmer, outlined = a running cue |
| Sequence | select | Go+, Toggle, Flash, Off, Goto ▾, Nothing | running (cue, next cue, fade bar) |
| Cue | Goto | Load, Toggle (Goto / Off), Nothing | current cue (green), a Load element while its cue is loaded; next cue dashed |
| Macro | run | Nothing | |
| View | call | Nothing | |

Elements without an object are drawings (boxes, text). Preset and cue
elements take their colour from the preset (a cue: its first colour preset).
An element wears its object's appearance (see
[Appearances](02-views-and-windows.md#appearances)), or one of its own picked in
the editor under **Look › Appearance** (a dropdown of full tiles). **Appearance
when lit** (Pult addition) swaps in another look while the element is lit:
group selected, sequence running, current cue, preset held.

**Copy into** (Pult addition) turns elements into switches for what a cue
plays. A tap merges the element's object into a target of the same kind, and
a second tap takes it back out. Groups add up their fixtures, in tap order. A
preset replaces every feature it touches in the target, so a row of colours
works like radio buttons while colour and dimmer sit side by side. The target
can be in the same pool or in the All pool. A MAtricks merges only the
settings it has: Block, Group, Wings, Width, Shuffle, Shift, Invert, Align,
Fade, Delay, Speed and Phase each replace only themselves, so Group 2 and
Block 2 combine while Group 4 replaces Group 2. Cues that use the target
update at once. Typed: `Copy Group 6 At 20 /Into`, and the same for `Preset`
and `MAtricks`. See [How do I bump any fixtures in any colour?](12-how-do-i.md#bump-any-fixtures-in-any-colour-from-the-layout).

**Menu elements** (Pult addition) put several objects of one kind into one
element. A tap opens a list of them, with the active one lit, and a pick runs
the element's action (Default, Copy into, Load...) on that object. The element
shows the active object's name, or its own text (Text tab) while none is
active. Two lines under its bottom edge, like a stack of tiles, mark it as a
menu. To make one, pick
the elements in Setup and tap **Make menu**. **Split menu** turns it back into
one element per object. In the editor, the **Object** tile lists the menu's
objects, and its list adds or removes them. A sequence element with the
**Goto ▾** action lists the sequence's cues, so a tap and a pick goes to that
cue (MA3's executor key Goto pop-up). The **Menu** tile in the Function tab
sets how the list opens: **List** (rows) or **Tiles** (a grid like a pool).
Presets show their pool-tile picture (colour, dimmer curve, position path,
gobo) in both, and in every other list of presets. A menu with **Copy
into** starts with **Off**: it takes what is lit back out of the target (the
same as tapping it again). A MAtricks setting is back to plain (Fade
and Delay: the cue's own times again); a preset or group is removed. Off is
marked while nothing is lit.

A pick closes the list when the menu's objects replace each other: cues of one
sequence, colours, fades, views. When some of them can be on together (groups,
a dimmer and a colour, Wings and Block, several sequences) the list stays open:
tap as many as you like, then tap outside to close it. The element then shows
all active names, and **Off** takes all of them out. In such a list,
entries with the same coloured border (Color, Dimmer, Fade, ...) replace each other.
The **Order** tile in the Function tab lists them **Unsorted** (as added) or
**By category** (Dimmer, Position, ... or Fade, Wings, ...).

Where only one entry can be on, the **Touch** tile sets what a touch does:
**Opens menu**, or **Next entry**: each touch runs the entry after the lit one,
in the list's order, and starts again after the last. With Copy into, **Off** comes
after the last entry, before the first (no segment is lit then). A swipe that starts on the
element goes one entry forwards (to the right) or back (to the left). Two fingers on the
element (or a right-click) then open the list. The stack becomes a row of
segments, one per entry, with the active one lit. It is offered for Copy into,
cues and sequences, where the element shows which entry is on.

**Setup** (MA3 Setup): the element editor stays open as a sidebar beside the
plan the whole time; tap or lasso picks elements to edit, in four tabs: **Function** (lit tiles **Object**,
**Tap**, **Into**, **Copy as** Merge / Overwrite, **On group**; each opens a
list), **Look** (Shape Rectangle / Square / Round, Size S / M / L (plus **Custom** once an element has its own size),
appearance, appearance when lit, fill for drawings, **Border** None / Thin / Medium / Thick and its colour, and Show: Colour edge, Function label,
ID, Value, Bar), **Text** (Show name, custom text, its position and size, which act on the custom text or, without one, on the name (custom text replaces the name). On boxes and tile elements a **Text** tile switches Inside / Outside: inside, Center / Top / Bottom / Left / Right place it in the element (no chip lit = the name's usual corner); outside, Above / Below / Left / Right put it beside the element. Fixtures and round elements keep Center = inside, the rest beside) and
**Position** (place, size, rotation). The header shows the element's address
(`Layout 1.5`); ✕ closes it. The **Undo** and **Redo** keys (Pult addition) in the Setup
row step through the changes made to this layout on this screen, until the page reloads; **Oops**
leaves layouts alone. Drag moves
elements, and the encoder bar moves, sizes and rotates them. One picked element
has white handles on its edges and corners: drag one to resize it, the opposite
side stays put; **S / M / L** drops the dragged size again. A drag snaps as
you go, so an element lands where you see it: its edges or centre line up with
another element's edges or centre when they come close (a blue guide shows
it), otherwise its left edge, centre or right edge (top, middle, bottom) goes
onto the grid. Several picked elements move as one block. Grid of elements and
Arrange (Line, Grid) put every element's left and top edge on the same snap grid.
Squares are 1, 1.5 and 2 units (S / M / L), so both their edges fit the ½ grid. For
elements placed off the grid earlier, pick them and tap Arrange > **Snap to grid**: each one
goes to its nearest grid spot. Hold Alt (Option)
to place freely, or set **Snap** to Off in the window settings. Set **Align to
elements** to Off there to drop the blue guides and snap to the grid only. The Setup row is
**+ Add ▾** (the selection, a pool object, a cue, a box or text; or type
`Assign Group 3` or `Assign Sequence 6 Cue 2` and tap the plan). **Box** is
drawn: drag it out on the plan. It starts as a frame, only a border you can see
through; its name goes in the Text tab, and Fill makes it solid. A box sits
behind what it holds, and a frame is picked by its border, so what is inside
stays free. Outside Setup, taps and lassos go straight through it. Then **Arrange ▾**
(Line, Grid, Circle, Align), **Duplicate** (copies of the picked elements, new numbers, placed right of them and picked so you can drag them on; fixtures have one spot per layout so they are skipped), **Remove**, **Layout ▾** (Rename, Grid of
elements…, Values, MAtricks, Canvas, Delete) and **Done**.

To copy elements into another layout, pick them and tap **Copy to ▾** (after Duplicate), then the layout; or type `Copy Layout 1.3 Thru 1.8 At Layout 2`
(or `Copy Layout 1.3 + 1.5 At 2`). The copies get new numbers after layout 2's
last element and keep their action, look and Copy-into target; they keep their
spots unless that would cover something, then the block goes below everything.
A fixture already in layout 2 is skipped. `Move Layout 1.3 Thru 1.8 At Layout 2`
takes them out of layout 1.

**Grid of elements…** builds a grid from **rows**. Each row has an optional
**Label**, a **What** and a **Tap**:

- **What**: pick a pool (Groups, any preset pool, Cues of a sequence,
  Sequences, MAtricks, Macros, Views), then tick its objects. Typing
  `4.1 Thru 4.8` (or `2 + 5`) in the filter ticks them, **All** takes every
  object of the pool, also ones stored later. While the list is open the field
  is armed: tap objects in any pool window to add them, in tap order.
- **Tap**: any element action (Default, Select, Go+, Flash, Copy into…).
  Preset rows can also call on a group (`Group g At Preset p`).
- **⋮**: this row's own shape, size, appearance and lit appearance; move,
  duplicate or delete the row.

**Start from** only fills in rows for you (Empty, Groups × a pool, Cues of a
sequence, a copy of another grid). **Look** sets shape, size, row labels,
function label and colour edge; **Place** puts the grid below the rest, where
you tap next, or (when editing) over the old one. The preview shows the result.
Nothing is created for you: a bump panel is just rows whose Tap is
**Copy into…** your own group and preset.

The result is ordinary elements, and the layout remembers the recipe: pick
one of its elements, then **Layout ▾ › Edit grid** to change the rows, or
**Update grid** to add objects stored since (rows set to All). Elements keep
their numbers (so `Layout l.e` macros still work); Update keeps each
element's own look.

Window settings, grouped: **Layout** (which one it shows: **Selected** follows
the Layouts pool and `Layout n`, a number keeps that layout), **Live** (**Lock**:
play only, with no Setup key, no moving elements and no zoom or pan; Show
selection, Fixture values, Show MAtricks), **Lasso** (into the selection grid
as 2D or one row; what a Setup lasso picks), **Plan** (grid, snap, align to elements, fit) and
**Window** (title bar, font size).
`Layout 2` shows layout 2, `Store Layout 2` stores the selection into it,
`Assign Group 3 At Layout 1` adds an element.

> **Differs from MA3:** "Preset on group" elements, the grid generator and the
> S / M / L tile sizes are Pult additions (on MA3 you build busking grids from
> macros).

In Setup, Arrange > **From stage (3D)** lays the fixtures out as they hang in
the [3D window](02-views-and-windows.md#3d), seen from above.

## Colour picker

*Color picker* window, or **Picker** on the encoder bar. Modes, along the top of the pop-up:

- **HSB**: colour field and brightness/saturation.
- **Fader**: RGB, CMY, HSB faders and Quality (how much white is added on
  fixtures with more than three emitters).
- **Gels**: Pult's own book (Kelvin 1800-10000 K and 28 stage colours); import
  your own gels as CSV or JSON, **Copy to Presets**.
- **Wheels**: colour wheel slots of the selected fixtures, with mixing.

Align works in the picker: the fan goes across the selection in HSB.

Touching a fader (or the B and Q bars in HSB) also makes it the focused
value, with a yellow frame: the select encoder (a browse knob, or a knob set
to *Select encoder* in Encoders mode) then turns it, 2 % per step, 0.1 % in Fine (Hue wraps
round). Its push opens the calculator for it.

> **Differs from MA3:** no CIE mode (Pult has no emitter data), no Lee/Rosco
> books (copyright).

## Features

The *Features* window (Add window › Tools, MA3's sMArt) shows what the
selected fixtures can do: gobos, wheel colours, shutter, prism, resets, one
tile each. The names and pictures come from the fixture files. Tap a tile to
put it in the programmer; the tile the fixtures are on now is lit. With mixed
fixture types selected, each type gets its own value for that name.

The window follows the feature group picked on the encoder bar. Its setting
**Shows** keeps it on one group, or on **All groups**. Every attribute has its
own category, named on the left with its current value. When the categories
don't all fit, tabs in the top row jump to them; you can also swipe through
the list. A window one row high shows one category, that of the encoder you
touched last.

Attributes without named steps in the fixture file (often Zoom and Focus) have
no tiles: turn their encoder.

> **Differs from MA3:** sMArt shows one attribute at a time; Pult shows all of
> the group at once. Editing channel sets from the window is not built.

## Programmer modes

| Key / keyword | What it does |
|---------------|--------------|
| **Highlight** | The selection (or the stepped fixture) at full and open white. Not stored. |
| **Blind** | The programmer stops going to stage. Windows show what it would look like. |
| **Preview** `Preview Cue 3` | Show a cue in the blind view, stage untouched. `Preview` again ends it. |
| **Freeze** | Output holds the current frame. |
| **Time** `ProgTime 2` | Programmer changes fade over 2 s. `ProgTime 0` turns it off. |
| **Stomp** | Running phasers on the selection stop and hold their value. |

## Fixture defaults

`At Default` loads the fixtures' default values. To change the defaults
themselves, see [Store Default](05-presets.md#store-default).

> **Not built yet (MA3 has):** Lowlight, Solo selection, Off/Knockout,
> programmer parts, MA3 Freeze priority, Park.
