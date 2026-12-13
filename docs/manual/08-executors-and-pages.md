# 8. Executors and pages

An **executor** is a fader with keys (or a single button) that plays
something: a sequence, a group master, a speed master. Executors are
numbered **page.slot** as on MA3: `Executor 1.5` is slot 5 on page 1;
`Executor 5` is slot 5 on the current page.

- **Fader executors** are slots 1-100: a fader and up to four keys. They are in
  the playback bar and the *Playbacks* window.
- **Button executors** are slots 101 and up: one key, no fader. They are in the
  *Button executors* window (MA3 2.101 and up).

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

## Executor settings

Open them by holding the executor's label, right-clicking the executor, or
typing `Edit Executor 1.5` (also **Edit** then the executor's key). Right-click
never fires the executor.

The pop-up follows MA3's Assign menu:

- **Title**: executor number and name, **Fix**, **Clear**.
- **Holds**: what is on it. The list has Sequences, Masters (Grand master,
  Rate master; only one executor can hold the rate master), Group masters
  and Speed masters.
- **This executor** (left): the executor drawn with its keys and fader. Tap a
  key or the fader to choose its function. **−/+** sets 1-4 keys.
- **Sequence n** (right): the sequence's settings, in groups **Playback**
  (Priority), **Speed** (Speed master, Rate master), **Protect** (Exclusive
  group, Off when overridden) and **MIB** (Move in black).

Lists open in the right pane; **Done** goes back. The *Executor config*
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
| Empty | Nothing (a controller LED for it stays dark) |

Default keys: Go+, Flash, Off. Button executors default to Toggle.

### Fader functions

| Fader | Does |
|-------|------|
| Master | Intensity of the sequence; auto start / off at zero apply |
| Temp | On while up, off at 0, whatever the auto settings |
| X-Fade | Moving end to end is a Go; the fader is the fade |
| Rate | Fade speed of this sequence, 50 % = normal |
| Speed | Phaser speed of this sequence, 50 % = normal |

## Priority

Every sequence has a priority: **Lowest, Low, Normal, High, Highest**.

- A higher priority always wins, for intensity too.
- At equal priority, intensity is HTP (the highest level wins) and everything
  else is LTP (the latest Go wins), per attribute.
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

Every Button executors window has the same number of buttons per row: the
button grid width (8 unless changed in Input mapping, the same grid the
controller rings move on). So an executor is always in the same place, at any
window size: with 8 per row, 109 starts row 2. Each window shows a fixed
bank, 8 × 4 by default (101–132), and a bigger window only makes the buttons
bigger. (MA3's executor windows are fixed blocks too, but their size is set
by the hardware; the Rows setting is Pult's own.) Narrower buttons drop the key mode,
then show the name only. A window too small for the whole bank shows part of
it, with **◂ ▸** (columns 1–4, 5–8) and **▲ ▼** (rows) at the bottom.

Settings: **Page** (follow the current page, or fixed), **Rows** (rows in
the bank, 4 by default; columns are the grid width), **First executor**
(the row the bank starts at: 101, 109, 117…; two windows can show different rows),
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

`Copy Executor 1.5 At 1.8`, `Move Executor 1.101 At 1.1` (between button and
fader executors too). Onto a taken executor, Copy asks to overwrite and Move
offers to swap the two.

> **Not built yet (MA3 has):** editing several executors at once, Kill,
> executor Time, Load, GoFast, Black, a Speed Scale per sequence.
