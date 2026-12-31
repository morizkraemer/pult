# 12. How do I…

Short recipes for common jobs. Each links to the chapter with the details.

## Cues

### …remove a colour from a cue?

What you want decides the method:

**A. The cue should no longer store colour for those fixtures** (in a
tracking sequence, the colour from an earlier cue then tracks in):

1. Select the fixtures: `Group 2`.
2. Put their colour attributes in the programmer, any value: tap any colour
   preset, or touch the colour in the Color picker.
3. `Store Cue 3 /remove`, or **Store**, tap cue 3, choose **Remove**.

Only *which* fixtures and attributes the programmer holds matters, not the
values. Pult also cuts them out of group and preset lines and keeps the rest
of those lines.

**B. The colour should stop in cue 3** (nothing tracks in; the fixtures go
back to what other playbacks or their defaults give): same steps, but
`Store Cue 3 /release`.

**C. The colour is its own line** (for example "Group 2: Preset 4.3"): in the
*Sequence sheet*, select cue 3, press **Delete**, tap the line under **Lines**.

To remove a fixture from a cue completely: select it, `At Default` (puts all
its attributes in the programmer), `Store Cue 3 /remove`.

→ [Store options](07-cues-and-sequences.md#store-into-a-cue-that-exists-store-options)

### …change a cue without touching the stage?

`Edit Cue 3` (or **Edit**, then tap cue 3 in the Sequence sheet). The cue loads into the
programmer in Blind; change it, `Store`, choose **Overwrite**. →
[Edit Cue](07-cues-and-sequences.md#edit-cue-blind-edit)

### …tweak what's on stage and keep it?

Change values while the cue runs, then `Update`. Values are changed where
they are stored (in the cue they track from). → [Update](07-cues-and-sequences.md#update)

### …snap lights up but fade them out slowly?

`Cue 3 CueFade 0/5`: intensity up and everything else in 0 s, intensity down
over 5 s. Or type `0/5` in the Fade cell of the Sequence sheet. →
[Split fade](07-cues-and-sequences.md#split-inout-fade-ma3-05)

### …insert a cue between two cues?

`Store Cue 2.5`. (**+ Add cue** under the Sequence sheet's list adds one after the last cue.)

### …make a cue run by itself after the previous one?

Sequence sheet > Cue settings > **Trigger**: tap to cycle Go → Follow (starts when
the previous fade ends) → Wait (n seconds after the previous cue started).

### …turn a sequence off by itself after the last cue?

In the Sequence sheet tap the **Trig** cell of the **Off** row under the cues:
Follow turns it off when the last cue has finished, Wait after n seconds.
The Off row's **Fade** is how long it fades out. →
[Sequence sheet](07-cues-and-sequences.md#sequence-sheet)

### …make a change in one cue only (not track on)?

`Store Cue 5 /cueonly`, or **Cue only** in the Store options pop-up. Cue 6
keeps what it had.

## Sequences and executors

### …select which sequence Store Cue goes into?

Tap the sequence in the *Sequences* pool, tap an executor's label, or type
`Sequence 3`. The Sequence sheet follows. → [Selected sequence](07-cues-and-sequences.md#the-selected-sequence)

### …put a sequence on an executor?

`Assign Sequence 3 At Executor 1.105`. Or hold the sequence's tile, slide to
**Assign**, tap the executor. Or open the executor's settings (hold its
label), **Holds**, pick the sequence. → [Assign](08-executors-and-pages.md#assign-something-to-an-executor)

### …copy a sequence?

`Copy Sequence 1 At 5`. Onto a number that is taken, Pult asks Merge or
Overwrite. Or **Copy**, tap the sequence tile, tap an empty tile. The copy is
not on an executor yet; assign it.

### …make a new sequence on an empty fader?

Build the look, **Store**, tap the empty executor. Pult makes a new sequence
with cue 1 (on the lowest free sequence number, as MA3) and puts it there.

### …stop a sequence fading out slowly, or cut it?

The **Off fade** (sequence setting, `Edit Sequence n`) is how long **Off**
takes. Press Off twice to cut it.

### …understand off fade vs out fade?

- **Out fade** is per *cue*: how fast intensity goes down when that cue
  plays (the 5 in `0/5`).
- **Off fade** is per *sequence*: how fast everything fades when you turn the
  sequence off.

### …keep moving lights from moving while they fade in (MIB)?

Turn on **MIB** for the sequence (executor settings > MIB, or `Edit Sequence n`). After each cue finishes, fixtures that are dark in it and lit in
the next cue move to the next cue's position, colour and beam in the dark. →
[MIB](07-cues-and-sequences.md#mib-move-in-black)

### …have an executor on every page?

`Fix Executor 1.110`, or **Fix** in its settings. It shows a FIX tag and covers
that slot on every page. `Fix Executor 1.110` again releases it. →
[Fix](08-executors-and-pages.md#off-off-fade-and-fix)

### …make one sequence win over another?

Give it a higher **Priority** (executor settings > Playback, or `Edit Sequence n`). Higher always wins, intensity too. At equal priority intensity is
HTP and everything else is LTP (latest Go). →
[Priority](08-executors-and-pages.md#priority)

### …make colour buttons that replace each other?

Put each colour on a button executor, then give their sequences the same
**Exclusive group** (executor settings > Protect). Pressing one turns the
others off with their off fade. → [Exclusive groups](08-executors-and-pages.md#exclusive-groups)

### …bump any fixtures in any colour from the Layout?

Set it up once. Make empty Group 20, Preset 21.20 and MAtricks 20. Make a
sequence whose cue 1 has one line: Group 20 · Preset 21.20 · MAtricks 20. Put
it on a button executor with a **Flash** key. On a layout, give group, colour,
dimmer and MAtricks elements the action **Copy into…** with those targets.
Live, tap the groups, a colour, a fade and a direction, then hold the key. Tap
an element again to take it out. The same works for a two-cue sequence on an
**X-Fade** fader, with position presets copied into each cue's preset.
→ [Layout view](04-selection-and-programmer.md#layout-view)

### …pick a bump's colour from the Layout and fade between colours?

Make the bump sequence one cue per colour (each cue: the group At its colour,
with a fade) and put it on a **Flash** or **Temp** key. On a layout, add those
cues as cue elements with the action **Load**. Tap a colour: it lights, but
nothing goes on stage, the cue is only loaded. Hold the key: the bump plays that colour. Tap another
colour while holding: it fades over with that cue's fade. Playing a loaded cue
uses the load up (like MA3), so set the sequence's **Restart** to **Current cue**:
then the next bump plays the last colour again.
→ [Playback](07-cues-and-sequences.md)

### …name a page and jump to it?

`Store Page 2 "Band"`, then `Page "Band"` or tap it in the *Pages* pool.

## Programmer and presets

### …take presets or a sequence from another show?

**Menu > Backup > Import parts**, tap that show, then **Import parts** (or **From a file**).
Tap what you want, check where it lands on the right, then **Read**. See
Partial show read in chapter 1.

### …change what fixtures rest at (Store Default)?

Select the fixtures, give them the values they should rest at, `Store
Default`. Release, `At Default` and idle fixtures now go there. `Store
Default /remove` goes back to the fixture type's defaults. →
[Store Default](05-presets.md#store-default)

Example: Stairville Remus QuadZoom, whose curve channel defaults to S-curve
and shifts mixed colours. Select the Remus, set their curve channel to
Linear on the encoder bar (Control feature group, or `Attribute "<name>" At
<value>` with the channel's name from the type), then `Store Default`.

### …make a colour preset that works on every fixture type?

Store it **Universal**: `Store Preset 4.7 /universal`, or set Preset Mode to
Universal in the Store settings first. → [Preset modes](05-presets.md#preset-modes-selective-global-universal)

### …fan values across fixtures?

`At 0 Thru 100`, or **Align** then turn the encoder. → [MAtricks](04-selection-and-programmer.md#matricks)

### …set fixtures one at a time?

Select them, then **Next** / **Prev** step through them; the encoder edits only
the current one. **All** goes back to all.

### …fan a position or run a color gradient over any group?

Make a [range preset](05-presets.md#range-presets): `Edit Preset 2.4`, **Range**, and
pick a preset for each end. It fits any number of fixtures.

## Phasers and speed

### …make a chase?

Select fixtures, `At 100`, **›** (next step), `At 0`. Turn the **Phase**
encoder for the chase spread, **Speed** for the tempo. Store into a preset or
cue. → [Phasers](06-phasers.md)

### …make a colour chase from presets?

Select fixtures, hold **Step** (or tap the step number to latch it) and tap
Red, Blue, Green presets. Each becomes a step.

### …make phasers follow a tap tempo?

Put speed master 1 on a fader: `Assign Master 3.1 At Executor 1.110`. Set the
sequence's **Speed master** to 3.1 (executor settings > Speed). Tap **Learn**
on the speed master's executor on the beat, or `Master 3.1 At BPM 128`. →
[Speed masters](09-masters.md#speed-masters-31---316)

### …follow the DJ's tempo?

Set the speed master's **BPM from** to **Ableton Link** (executor settings, or the **Link** tile in the Masters window).
The DJ software or app has to have Link switched on and be on the same network.
→ [Tempo from Ableton Link](09-masters.md#tempo-from-ableton-link)

### …see what the DJ is playing?

Run linkscope on the DJ network and open a **DJ decks** window (Add window >
More > Playback). → [DJ decks window](09-masters.md#dj-decks-window)

## Show and setup

### …store and clear with single keys on my laptop keyboard?

Press **F10** or tap **ShCuts** on the command line. Then **S** is Store,
**C** Clear, **D** Delete, **L** Label, and numbers still type: **S** **5**
Enter stores cue 5. → [Keyboard shortcuts](02-views-and-windows.md#keyboard-shortcuts)

### …put my own command on a key (e.g. F1 = Go+ on executor 1.1)?

Menu > **Keyboard shortcuts** > **New shortcut**, press F1, pick **Command**,
type `Go+ Executor 1.101`, **Run at once**, **Save**. → [Your own shortcuts](02-views-and-windows.md#your-own-shortcuts)

### …let an iPad only play, not change anything?

Open Pult on the iPad once, then on another device tap it in Menu > **Devices**
and pick **Playback only**. It stays that way in every show. →
[Screens and devices](01-getting-started.md#screens-and-devices)

### …start a new show but keep my patch?

Menu > Backup > **New show**, set **Patch** to Keep (Views,
controllers and DMX protocols are kept by default), give it a name. → [Shows](01-getting-started.md#shows-saving-and-autosave)

### …make cheap dimmers fade smoothly or stay dark at the bottom?

Patch > **DMX curves**. Select the fixtures, pick **Square** (smoother low
end) or a custom curve with a **Min · DMX** where the lamp starts to glow,
then tap **All *type*** for every fixture of that type, or **n fixtures** and
Apply for just these. → [DMX curves](03-patch.md#dmx-curves)

### …make a pool window start at object 41?

Tap the pool's title block for its settings, then **First index** >
**Type…** > `41`. **1** sets it back. → [Window types](02-views-and-windows.md#window-types)

### …see my rig in 3D?

Add window > Tools > **3D**, tap **Setup**, select fixtures and tap **Place**,
then drag them where they hang. → [3D](02-views-and-windows.md#3d)

### …go back to an older version?

Menu > Backup > **Load**, tap the arrow in front of the show, tap the version, then **Load**.

### …play the F1's pads on my button executors?

They follow the controller ring: drag its tag in the *Button executors*
window over the buttons you want, and press **Shift** on the F1 to put the
pads on the ring. → [Controller ring](10-controllers.md#controller-ring-pad-controllers)
