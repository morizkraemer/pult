# 8. Executors and pages

An **executor** plays something: a sequence, a group master, a speed
master. Like MA3, every executor has **one key**; some also have a **fader**
or a **knob**. Executors are numbered **page.slot**: `Executor 1.205` is
slot 205 on page 1; `Executor 205` is slot 205 on the current page.

**Surfaces define which executors exist** (*Menu > Surfaces*, see
[Controllers](10-controllers.md#surfaces-define-the-executors)). Surface 2
has executors 201-299, numbered in reading order: a fader with the key
under it is one executor, every other key is one too. A show starts with two
touch surfaces: **1 Faders** (10 faders with a key, 101-110) and **2
Buttons** (8 × 4 keys, 201-232). Executors that are on no surface can't be
assigned. All surfaces follow the page.

> **Pult addition:** MA3's executor rows are fixed by its hardware
> (101-190 keys, 201-290 faders …). In Pult the surfaces you build set them,
> so the numbers match your controller.

## Assign something to an executor

| To | Do |
|----|----|
| Put a sequence on an executor | `Assign Sequence 3 At Executor 1.5` |
| Same, by tapping | Hold the sequence tile, slide to **Assign**, tap the executor |
| Same, in settings | Open the executor's settings, **Holds**, pick the sequence |
| Store a new sequence on an empty executor | **Store**, tap the empty executor (or `Store Executor 5`) |
| Group master | `Assign Group 2 At Executor 1.9`, or **Holds** > Group masters |
| Grand master, rate master | Executor settings **Holds** > Masters |
| Speed master | `Assign Master 3.1 At Executor 1.11`, or **Holds** > Speed masters |
| Empty it | `Delete Executor 1.5`, or **Clear** in its settings |

The same sequence can sit on several executors; they share one master level.

### Spread a sequence down a strip

Executors stacked directly on top of each other in one column of a surface (for example an F1 strip: knob, pads, fader) that hold the same sequence are drawn as **one tile**: one frame in the sequence's colour and one display, on the strip's fader (or its top executor when it has no fader); the other executors show only their key, knob or fader. A knob or fader can still have its own display: set its **Display** from **None** to a mode in Executor settings. Each stays its own executor with its own settings. A gap (an empty or other executor) splits the tile. MA3 stretches executors across columns; spreading down a column is a Pult addition.

| To | Do |
|----|----|
| Spread by dragging | **Setup** in the Playbacks title bar, then drag the gold handle on the tile's top or bottom edge over the slots; let go |
| Take executors off again | Drag the edge back (one **Oops** undoes a whole drag) |
| Spread from the list | **Setup**, tap the empty slot under or over the sequence, pick **Spread … here** |

Speed masters and the rate master spread the same way: dragging the edge in
Setup adds executors with the next of Learn, Half, Double, Speed1 (rate
master: Half, Double, Rate1), and all faders of one master stay at one level.

With **Display only** the spread is one display over the whole strip. Executor settings of any executor in a spread show the whole strip: the strip's Display part, then each knob (with its own Display, None by default), fader and key of the strip with its number; tap one to change it.

New executors in the spread get the next key function the sequence doesn't use yet: Go+, Go-, Flash, Pause, Top, Off. A red frame while dragging means another executor is in the way, and nothing changes.

## Executor settings

Open them by tapping the executor in **Setup** mode, right-clicking the executor, or
typing `Edit Executor 1.5` (also **Edit** then the executor's key). Right-click
never fires the executor.

**Setup** mode: the Setup key by the page selector, or hold any executor (or an
empty slot, or a knob) in the playback bar or Playbacks window. While it is on,
a bar floats at the top of the screen; tap **Done** on it, or press Esc, to leave.
In Setup, tapping an executor opens its settings and dragging moves it.

The pop-up follows MA3's Assign menu:

- **Title**: executor number and name, **Fix**, **Clear**.
- **Holds**: what is on it. The list has Sequences, Masters (Grand master,
  Rate master; only one executor can hold the rate master), Group masters
  and Speed masters.
- **Display**: what the executor's label shows: **Name** (name and current
  → next cue), **Cue stack** (current cue and the ones after it), **Next
  cue** (current and next cue with its timing) or **Value** (name and the
  level, big). Masters offer Name and Value.
  Every label has two rows, and what the executor is doing is the big
  one. While a sequence runs, the big row is the cue number and cue name
  and the small row above is the executor name with `› next`; when it is
  off, the name is big and the small row says "off" (or "group master").
  A loaded cue, a speed or rate value and Blackout are big too. The level
  sits small at the end of the small row (XF/TMP/SPD in front for other
  fader functions; left out for a Master fader at full and where the fader
  or dial shows it). Tiles under 38 px put it on one line: the name small
  and the cue big, or under 130 px wide the name and cue number.
  In Display only, a tile with room left shows a small map of its
  controls in the bottom-right corner: one line per fader, knob or key
  (all of a spread's), in the order they sit on the console, each with
  its function (Master 100, Speed 50, Flash, Learn …) and its symbol in a
  column on the right. It only shows; press the controller or use a
  touch surface to play them.
  The executor number shows only while you type a command
  (Pult addition), and always on empty executors.
  The cue stack also shows a running X-Fade or Temp fade: the cue it leaves
  dimmed above, the current row filling with the fader and its %.
- **Tap does**: what tapping the executor's display does (Pult addition;
  MA3's label tap only selects): any key function, Select by default. A
  typed command (Edit, Store, Assign, Label…) still takes the tap first.
- **This executor** (left): its key and, when its surface gives it one, its
  fader or knob. Tap the key or the fader to choose its function. Below: the
  surface it sits on.
- **Sequence n** (right): the sequence's settings, in groups **Playback**
  (Priority), **Speed** (Speed master, Rate master), **Protect** (Exclusive
  group, Off when overridden) and **MIB** (Move in black).

Lists open in the right pane; **Done** goes back. Tiles that cycle on a tap
(Priority, Restart) open their list on hold or right-click. The *Executor config*
window shows the same for the selected executor.

### Key functions

| Key | Does |
|-----|------|
| Go+ | Next cue; starts the sequence if off |
| Go- | Previous cue |
| Flash | Full while held, whatever the fader |
| Temp | On while held, at the fader level |
| Toggle | Off if running, else Go |
| Swap | Flash, and every other sequence to 0 while held |
| Top | Back to the first cue |
| Pause | Freeze fades and triggers |
| Off | Fade out over the off fade |
| Select | Select this executor: its sequence becomes the selected sequence (MA3 Select) |
| SelFix | Select the fixtures the sequence uses (MA3 SelectFixtures) |
| Solo | Go here, Off on every other sequence |
| Learn | Tap tempo on a speed master; Go on a sequence |
| Half / Double | Speed master: half / double its BPM. Rate master: half / double its level (MA3 HalfSpeed / DoubleSpeed) |
| Speed1 | Speed master: back to 60 BPM with its fader in the middle. Sequence with a Speed fader: that fader and its Speed knob back to the middle; a speed master it follows stays as it is (MA3 Speed1) |
| Fader 50 % | Speed master: its fader back to the middle (x1); the BPM, tapped or from Link, stays (Pult addition) |
| Rate1 | Rate master: fader back to the middle (1:1). Sequence with a Rate fader: that fader and its Rate knob back to the middle (MA3 Rate1) |
| Black | Grand or group master at 0 while held |
| Load | Opens a list of the sequence's cues; the cue you pick is loaded: the next Go, Flash or Temp starts there. The loaded cue gets an **L** in the Sequence sheet and the key lights until the cue plays (MA3 Load) |
| Goto | The same cue list; the cue you pick plays at once with its own fade (MA3 Goto). While the list is open the executor's own knob or fader scrolls it and its key picks ([Controllers](10-controllers.md)) |
| Empty | Nothing (a controller LED for it stays dark) |

The key list only offers what fits the executor's object (MA3 greys the
rest out): sequences get the playback keys (Speed1 only with a Speed fader,
Rate1 only with a Rate fader); a
**speed master** Learn, Half, Double, Speed1; the **rate master** Half,
Double, Rate1; the **grand master** and
**group masters** Flash (full while held) and Black. Select and Empty fit
everything. Assigning a master gives its key the first one that fits
(Learn, Half, Flash).

Default keys: Go+, Flash, Off. Button executors default to Toggle.

### Fader functions

| Fader | Does |
|-------|------|
| Master | Intensity of the sequence; auto start / off at zero apply |
| Temp | On while up, off at 0, whatever the auto settings; the position is how far the cue's fade has run (colour and position too), not a master |
| X-Fade | Moving end to end is a Go; the fader runs the cue's timing (a 0 s cue fades over the whole travel). A value only one of the two cues has fades from / to what shows without the sequence, e.g. the default. After a key such as Top halfway, the next move fades on from there |
| Rate | Fade speed of this sequence, 50 % = normal |
| Speed | Phaser speed of this sequence, 50 % = normal |

**On release** (executor settings, Fader page; speed, rate and group
masters on their settings page): **Stay**, **Back to 50 %** or **Back to 0**
when you let go of the fader or knob. Pult addition, e.g. a speed master
that springs back to ×1 after you push it, keeping the tapped or Link BPM. It
works on faders and knobs on screen, and on motor faders that report touch
(X-Touch, or **Touch** learned in *Menu > Surfaces*); the motor drives the
fader back. Other hardware faders can't tell Pult that you let go and stay
where they are: use the **Fader 50 %** key for those.

**Double tap: 50 %** (fourth On release choice, faders only) leaves the fader
where you let go; two quick taps without moving it send it back to 50 %. It
works on the same faders as above. One tap does nothing, so brushing a fader
is safe.

**Hardware travel** (just below On release): **Full**, **3/4**, **2/3** or
**1/2** of a hardware fader's way goes from 0 to full. Pult addition for long
faders (X-Touch): a dimmer set to 1/2 is full halfway up; pushed higher it
stays full, and a motor fader that reports touch glides back to the halfway
line when you let go. The motor shows every level on the shorter way (full
parks at the line) and never pushes while your hand is on the fader. It
belongs to the executor, so it changes with the page. Faders on screen keep
their whole length.

## Priority

Every sequence has a priority: **Lowest, Low, Normal, High, Highest**.

- A higher priority always wins, for intensity too.
- At equal priority, intensity is HTP (the highest level wins) and everything
  else is LTP (the latest Go wins), per attribute.
- A phaser counts like a value: a Go in another sequence (or a higher
  priority) takes its attributes, and the phaser stops on them.
- The programmer is always on top.

Set it in executor settings (Playback) or the sequence settings pop-up (`Edit Sequence n`).

> **Differs from MA3:** MA3 also has Super, Swap and HTP priorities. Pult has
> the five above only.

## Off, off fade and Fix

- **Off** fades the sequence out over its **off fade** (sequence setting). A
  second Off during that fade cuts it.
- **Fix** (`Fix Executor 1.5`, or **Fix** in its settings) shows the executor
  at its slot on *every* page, covering whatever that page has there. A dashed
  frame and **FIX** tag mark it. `Fix Executor 1.1 Thru 1.5`; `/on` and `/off`
  force it.

## Exclusive groups

> **Pult addition, not in MA3.** (MA3's nearest things are Kill and Off when
> Overridden.)

Put sequences in the same exclusive group (1-16) and starting a cue in one
turns off every other running sequence of the group, each with its own off
fade. Use it for looks that should never stack, such as several colour
washes on button executors.

Set it in executor settings, **Protect > Exclusive group**. The list shows
which sequences are already in each group. Executors show an **X1** … **X16**
tag next to FIX.

The group belongs to the sequence, so it works from any executor and from
`Go Sequence n`. Flashing a member also turns the others off.

## Pages

| To | Do |
|----|----|
| Change page | ◂ ▸ in the Playbacks title bar, `Page 2`, `Page +`, `Page -`, `Page "Band"` |
| Name a page | `Store Page 3 "Encore"` or `Label Page 3 "Encore"` |
| Copy / move a page | `Copy Page 1 At 3`, `Move Page 1 At 3` |
| Delete a page | `Delete Page 3` |
| See all pages | *Pages* pool, or tap the page name in the Playbacks title |

Running executors keep running when you change page. Button executors change
page with the faders. Page +/- goes past the last used page, so new pages
appear as you need them (up to 9999).

> **Differs from MA3:** the page is the same on every screen (MA3 has a page
> per user).

## Button executors window

Shows the surface the controller rings move on (the Buttons surface) as a
grid. A *Playbacks* window can show any surface in its shape (setting
*Surface*), this window adds pages, rows and ring options for a button page.

Every Button executors window has the same number of buttons per row: the
button grid width (the width of the ring surface, 8 for the Buttons
surface). So an executor is always in the same place, at any
window size: with 8 per row, 209 starts row 2. Each window shows a fixed
bank, 8 × 4 by default (201–232), and a bigger window only makes the buttons
bigger. (MA3's executor windows are fixed blocks too, but their size is set
by the hardware; the Rows setting is Pult's own.) Narrower buttons drop the key mode,
then show the name only. A window too small for the whole bank shows part of
it, with **◂ ▸** (columns 1–4, 5–8) and **▲ ▼** (rows) at the bottom.

Settings: **Page** (follow the current page, or fixed), **Rows** (rows in
the bank, 4 by default; columns are the grid width), **First executor**
(the row the bank starts at: 201, 209, 217…; two windows can show different rows),
**Controller ring** (a narrow window shows that ring's buttons), **Empty**
(off leaves empty places blank, so the others keep their places),
**Label** (number, name and key, or name only). The header bar of each button
shows number, FIX and key mode: tap to select, hold to open settings. The key
below plays it.

## Running playbacks

The *Running playbacks* window lists every running sequence: page and slot,
name, current cue, and **Off**. Wider windows add **Go+**, a filter (all, this
page, other pages) and the level. **Off all** turns everything off.

## Copy and move executors

`Copy Executor 1.105 At 1.108`, `Move Executor 1.201 At 1.101` (the key goes
along). The target must be on a surface. Onto a taken executor, Copy asks to overwrite and Move
offers to swap the two. On screen: in **Setup** mode, drag an executor onto
another to move it there, or swap the two.

> **Not built yet (MA3 has):** editing several executors at once, Kill,
> executor Time, GoFast, Black, a Speed Scale per sequence.
