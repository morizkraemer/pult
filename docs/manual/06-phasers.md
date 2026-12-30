# 6. Phasers

Pult's moving effects are MA3 phasers: a few **steps** of values the fixtures
move between, spread in time across the selection. There is no separate
effects engine and no "make an effect" key.

## Make a phaser from the programmer (steps)

The encoder bar's step bar reads `‹ 1/1 ›  All`.

1. Select fixtures and give them a value (step 1).
2. Press **›** (or `Next Step`): the bar shows `2/1`, an empty step 2.
3. Give a value. Now there are two steps: the fixtures move between them.
4. More steps the same way. **All** (`Step All`) edits every step at once.

With **Step** held (tap the step number to latch it), each preset you tap
goes into its own step: tap Red, Blue, Green for a three-colour chase. A
latched Step lets go on Clear and on a new selection.

Selecting new fixtures goes back to step 1, so their first value is a plain
value. Selecting the same fixtures again, or taking some out, keeps the step.

| Typed | Result |
|-------|--------|
| `Next Step`, `Prev Step` | Move through the steps |
| `Step 3` | Go to step 3 |
| `Step All` | Edit all steps |
| `Delete Step 2` | Remove step 2 (one step left = a static value again) |

A new step phaser runs at 60 BPM, one beat per step.

## Speed, phase and the other layers

Switch the encoder bar to a phaser layer group:

| Layer | Meaning |
|-------|---------|
| **Speed** | BPM of the phaser (or linked to a speed master, see [chapter 9](09-masters.md)) |
| **Phase** | Where each fixture is in the cycle. Turning fans it: fixture k of n gets k/n of the turn, so a turn from 0 makes a chase. |
| **Measure** | Beats per cycle. Unset, the cycle is the step widths added together. Quarter beats, eighths in Fine. |
| **Width** | A step's length in beats. A wider step makes the whole phaser slower unless Measure is set (same as MA3). |
| **Accel / Decel** | How the move into a step eases (MA3's proportional accel/decel). |
| **Transition** | How much of the step is moving versus holding. |

`Phase 0 Thru 270` sets a spread; `Phase Reset` puts all fixtures in phase.
MAtricks (Blocks, Groups, Wings) decide which fixtures share a phase.

A fixture with cells (an LED bar, a tube pair) is one place in the spread,
like in MA3: all its cells run on the fixture's phase. To chase across the
cells, select them (`Down`, or `301.1 Thru 301.10`) before applying the phaser.

## Store a phaser

Phasers live in presets (MA3): `Store Preset 2.5 "Circle"`. Apply it like any
preset. Store the programmer into a cue to put the phaser in the cue.

A phaser preset keeps the spread it was stored with (MA3: per-fixture phase
in the preset). A dimmer wave stored with Wings, Blocks or Groups comes back
the same way on the same fixtures; on other fixtures the stored MAtricks are
laid over the selection. MAtricks you set before recalling still win, and
the MAtricks **Phase** layer wins over the preset's own phases.

## Phaser editor

The *Phaser editor* window edits the programmer's phasers. Calling a phaser
preset shows it in the editor at once and brings its feature group to the
encoder bar (MA3). At large sizes it has:

- **Step bar** with step selection. It is the same step as the encoder bar's
  step bar.
- **2D view** for Pan/Tilt: drag points, **Move handles** for the curve
  handles, **Select / lasso**, Mirror X/Y/Time, Swap XY, Flip, Reset spline.
- **1D view** stacked per attribute. Dragging a point up or down changes
  that attribute alone; dragging sideways moves that attribute's step in time
  without the others (MA3 Width per attribute). The row of attribute ticks
  (MA3 At Filter) only filters the shared step timing: with all ticked, a
  time drag moves the step for every attribute. The encoder bar's **Width**
  layer likewise sets only its attribute's step width. An attribute with both layers gets an **Abs** and a **Rel** row.
- **Abs** and **Rel** layers together (absolute values plus a relative move).
  When a phaser has both on Pan/Tilt, the 2D view opens on **Abs+Rel**, so
  neither layer is hidden; tap **Abs** or **Rel** to edit one alone.
- **Sheet** view: steps × attributes as numbers.
- Settings: Speed, Speed master, Phase, Width, Transition, Base, Size,
  On stop (fade, snap, finish) with stop fade, NShot, Direction.

### Changing a phaser preset

As on MA3, a phaser preset changes only when you store it. Changing a
called phaser preset, in the editor or with the encoders, copies it into
the programmer as the programmer's own phaser. The header then says
**Prog · 2.5** and *changed, not stored*. The preset, and every cue that
uses it, stay as they were. To keep the change:

- `Update Preset 2.5` writes it back into the preset, and the cues that
  use the preset follow.
- `Store Preset 2.9` makes a new preset from it.
- Store into a cue puts it in the cue as its own phaser, without the
  link to the preset.

Clear throws the change away. `Edit Preset 2.5` (or hold the tile, **Edit**)
opens the [preset editor](05-presets.md#preset-editor) on its phaser: changes go
straight into the preset, and the *Phaser editor* window says **Edit 2.5**. A phaser preset tapped in the editor's pool
with no fixtures selected is shown but can't be changed: select fixtures
and tap it to call it, or use Edit Preset.

When a sequence goes off (Off, Temp or Flash released, Solo, exclusive group),
its phasers leave with the sequence's **Off fade**, like MA3: Off fade 0 cuts
them. **Stop fade** is used when a phaser leaves the programmer or a cue
change without a fade time.

The bars, the 1D curves and the 2D preview show the **output**: the absolute
value plus the relative move, as the engine sends it (in the 1D view the
output is the white line, the Abs layer dashed under it). The preview runs on
the engine's phaser clock, so it moves in step with the stage, and it follows
the MAtricks Phase layer ("from MAtricks Phase" under Phase).

Medium windows show the curve and steps; small ones the curve and a preview.

The **2D Bar** layer on the encoder bar moves, scales, rotates and stretches a
Pan/Tilt shape.

## Shapes

The *Shapes* pool holds MA3 shapes. Select fixtures and tap one (or type
`Shape 12`):

- **Circle, Figure 8, Rectangle** bring their own Pan and Tilt movement, around
  where the fixtures point. They work from any feature group.
- **Random** gives new values on every tap.
- The others (Linear, Sine, Ease in, Snap, Swing, Saw up, Pulse 20 %…) are
  **curves**: they say how a phaser moves between its steps. With a phaser
  running on the open feature group, a curve changes that one. With none, it
  starts two steps on the attribute you picked: the encoder you tapped last,
  else the attributes that hold values, else the group's first (Pan).

Speed, size and the attributes a shape is not for stay as they were. A shape
goes into the phaser already running on the selection; if that would bend what
the phaser does with its other attributes, it starts a phaser of its own.

The phaser stays linked to its shape's curve. If the shape's curve changes,
every phaser linked to it follows, in presets and cues too; the size of the
movement does not change. *Unlink shape* in the Phaser editor's Shape list ends
the link.

The standard shapes are **locked**, as on MA3 (padlock on the tile). To make your
own, `Copy Shape 2 At 20` and `Edit Shape 20`, or store the edited phaser's
curves with `Store Shape 20 "Kick"`. `Unlock Shape 2` and `Lock Shape 2` work on
any shape, as does Lock in the shape's settings (hold the tile > *Settings*). A locked shape can't be edited, renamed, moved, deleted or
overwritten.

## Stomp

**Stomp** stops running phasers on the selection and holds the value they
were at. `Stomp FeatureGroup "Position"` or `Stomp Attribute "Pan"` limits it.

> **Differs from MA3:** Pult adds **Size** and **On stop** to phasers. A curve
> tapped with no phaser running starts one; MA3 needs steps first. MA3's
> Auto view in the editor and handles in the Abs+Rel view are not built.
> Speed Scale per sequence is not built.
