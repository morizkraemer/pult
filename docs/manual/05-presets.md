# 5. Presets

A preset is a named set of values (or a phaser) you apply to fixtures. Cues
that use a preset keep a link to it: change the preset and every cue using it
changes.

Like MA3, a preset holds its values in steps. A plain preset is one step. A
value set in one step only is fixed; a value set in two or more steps moves
(a phaser). An attribute is either fixed or moving, never both, so a phaser
preset can't hide a fixed value under its phaser.

## Preset pools

Numbered as on MA3: **Preset pool.number**.

| Pool | Feature group |
|------|---------------|
| 1 | Dimmer |
| 2 | Position |
| 3 | Gobo |
| 4 | Color |
| 5 | Beam |
| 6 | Focus |
| 7 | Control |
| 21 | All (any attributes) |

The *Presets* window shows one pool, or **dynamic**: it follows the feature
group picked on the encoder bar. With Color picked, `Preset 3` means 4.3, as
tapping tile 3 in the dynamic pool does. The feature group belongs to the
programmer, not to one screen: pick Position on any screen and the encoder
bars and dynamic pools on every screen go to Position too (as on MA3, where
it is part of the user profile).

Tiles show the preset's mode letter (S, G or U, see below), ∿ when the
preset holds a phaser, a line with two dots when it is a
[range](#range-presets) and the MAtricks sign when it plays with
[its own MAtricks](#presets-with-matricks-and-fades). The pool title shows the Store settings' default mode
("Dyn G").

## Store a preset

1. Select fixtures and give them values.
2. `Store Preset 4.5 "Red"`, or **Store** and tap an empty tile.

A feature pool only takes values of its feature group: storing colour values
into the Position pool stores nothing and says so. Pool 21 All takes
everything.

With an empty programmer, Store makes an empty preset in a free slot (MA3
stores anything empty); a preset that exists is left alone. Empty presets are
handy as targets for Layout elements with **Copy into**.

With only a preset called in the programmer, Store makes a preset that
[follows it](#a-preset-that-follows-another-one).

**A mix** works too: call Red and Wash Stage, type the dimmer at 80 and store.
The values from Red and Wash Stage [stay linked](#presets-that-take-values-from-others)
to them, the 80 is the new preset's own. Turn **Store settings > Link presets** off to
store all of them as own values, without a link.

With **Store settings > Source** on Output, Store takes what the lamps show now
instead ([chapter 7](07-cues-and-sequences.md#store-settings)).

Storing into a preset that already holds something asks (Store options
pop-up): **Merge** (add the programmer), **Overwrite** (replace),
**Remove** (take the programmer's attributes out), **Cancel**. Type the
option to skip the question: `Store Preset 4.5 /merge`.

### Empty a preset but keep it in the pool

Select the fixtures, put their attributes in the programmer (any value: tap
the preset itself, or tap the feature group twice on the encoder bar so its
attributes turn active), then **Store**, tap the preset, choose **Remove**
(or `Store Preset 4.5 /remove`). Only *which* fixtures and attributes are
active counts, not the values. The preset keeps its number, name and look;
with nothing left it stays in the pool as an empty tile. If the preset held
none of those attributes for those fixtures, the command line says
"nothing removed".

## Apply a preset

Select fixtures, then tap the tile, or `Preset 4.5`, or `Group 2 Preset 4.5`,
or `At Preset 4.5`.

Hold **Step** (or tap the step number on the encoder bar to latch it) and tap
several presets: each goes into its own phaser step. See
[chapter 6](06-phasers.md).

## Preset modes: Selective, Global, Universal

As on MA3, a preset stores values at one of three levels:

| Mode | Letter | Stores | Applies to |
|------|--------|--------|------------|
| Selective | S | values per fixture | only the fixtures it was stored with |
| Global | G | values per fixture type | any fixture of the same type |
| Universal | U | one value per attribute | any fixture with that attribute (colours are converted between RGB, CMY and wheels) |

- **Store settings > Preset Mode** (hold **Store**) is the default for new
  presets.
- A preset keeps its own mode: Store and Update into it later write in that
  mode.
- Type `/selective`, `/global` or `/universal` to use another mode for one
  Store.
- Change a preset's mode: `Edit Preset 4.5`, tap **Preset Mode**.
- A preset with nothing for the selection is greyed out and a call is
  refused, as on MA3: a Selective preset needs one of its stored fixtures, a
  Global one a fixture of a stored type. A Selective colour preset colours
  only its stored fixtures.

Every list that picks a preset (cue line Values cell, Layout and Add >
Preset, menu elements, Copy into) has a tab per preset pool.

## Preset editor

`Edit Preset 4.5`, or hold the tile and pick **Edit**. The programmer and the
selection stay as they are; every change goes into the preset at once, and
**Oops** takes it back.

Along the top: the name (tap it to rename), **Appearance**, **Tap does**,
**Preset Mode**, **Lock**, **Takes from** (the presets it takes values from) and
**Used in** (the cues, layouts and presets that use it). Tap one in either list to
go there.

On the left are the values, one of four kinds:

- **Own values**: a table with a column per attribute and a row for all
  fixtures, each fixture type or each fixture. Tap a value to type it. A white
  value comes from the preset named under it; typing over it makes it the
  preset's own (yellow).
- **From a preset**: pick the preset it follows (see below).
- **Range**: points the values run through over the fixtures (see below).
- **Phaser** (or **New phaser**): the curve and a block per step. **Own
  values** turns a phaser back into the fixed values of its first step.

On the right are the MAtricks the preset plays with.

**Tap does** gives this one preset its own
[Pool action](02-views-and-windows.md#windows): At, SelFix / At or None. "As the
pool is set" follows the window.

## A preset that follows another one

A preset can take its values from another preset of the same pool: change the
first one and the follower changes with it. Use it for two versions of one look,
such as "Crowd" and "Crowd fan" with a fade over the fixtures.

- In the editor: **From a preset**, tap the preset.
- By Store: call the preset, then `Store Preset 2.9`. MAtricks that are
  set go in too.

Storing, updating or typing other values into the follower gives it its own
values and ends the link. When the first preset is deleted, the follower keeps
its last values.

## Presets that take values from others

MA3 calls these embedded presets. Each value stored from a called preset stays
linked to it: change Red, and every preset (and cue) that took its red from it
changes too. The tiles show it with MA3's arrows:

- **Line over the arrow:** takes values from other presets.
- **Line under the arrow:** other presets take values from it.
- **Line over and under:** both.

`Edit Preset` shows which value comes from where. A link ends when you type,
store or update another value there, or when the source preset is deleted; the
value stays. A phaser or a range preset is not linked this way: a phaser is
copied in, a range leaves each fixture's value.

## Range presets

A range preset is made of a few points. The first fixture gets the first
point, the last fixture the last one, and the fixtures between them get the
values in between, however many there are: "-45 thru 45" on any group, or blue
to magenta to yellow.

1. `Edit Preset 2.4`, tap **Range**. What the preset held is the first point.
2. **+ Add point**: pick a preset of the pool, or **Own values**. Tap a number to
   type it; that turns a linked point into own values (yellow).
3. Drag a point by its grip to move it, × removes it.

The **Preview** shows what a row of 4, 8, 12 or 24 fixtures gets.

A point that uses a preset stays linked: change that preset and the range, and
every cue using it, changes too. If it is deleted, the point keeps its values. A
point can't use a phaser or another range.

**All pool:** there is a column per feature group, and each cell picks a preset
of that pool. An empty cell says "runs through": the value goes straight from
the point before to the point after. **+ Type** adds a feature group.

**Order:** the fixtures count in the order of the group or selection, or along its
selection grid (columns; rows when there is only one column). MAtricks shape
it, so X Wings 2 mirrors it: MAtricks on the cue line win over the preset's own. Cells sit where their fixture sits;
select the cells to run a range across them.

Gobo and color wheels and control channels don't blend: each fixture takes the
nearest point.

Store into a range preset turns the range off and stores the values. The points
stay, tap **Range** to get them back. **Update** is refused; change the points
in the editor. Copy into (Layout) can only overwrite with or over a range.

> **Differs from MA3:** MA3 calls this MAgic, a button in the preset editor, where
> each recipe line is a point. In MA3 a called MAgic preset leaves hard values in
> the programmer; in Pult it stays linked to the preset.

## Presets with MAtricks and fades

A preset can keep MAtricks, so it always comes in the same way: its **Fade**
and **Delay** fan over the fixtures you call it on, and Blocks, Groups and
Wings shape the fan. A phaser preset also takes its places, Phase and Speed
from them.

- In the editor: the MAtricks on the right.
- By Store: the MAtricks set in the programmer are stored with the preset, unless
  **Store settings > MAtricks** is off. The values they gave are stored either way.

Tapped in the pool, the preset fades in by them right away. In a cue line they
show grey in the MAtricks column; MAtricks on the line itself win.

> **Differs from MA3:** MA3 does this with recipe lines inside the preset,
> which also hold a group. A Pult preset has no group: it plays on the fixtures
> you call it on.

## Locking a preset

`Edit Preset 4.1` and tap **Lock**, or type `Lock Preset 4.1 Thru 4.6`
(`Unlock Preset 4.1` opens it again). A locked preset shows a padlock. It can
still be called, but Store, Update, Label, Move, Delete and a changed Preset
Mode are refused. A copy starts unlocked.

## Update

`Update Preset 4.5` writes the programmer's values into the preset, in the
preset's mode. A called preset never changes by itself: changed values (and
a changed phaser, see [chapter 6](06-phasers.md#changing-a-phaser-preset))
stay in the programmer until Update or Store. (A bare `Update` updates the current cues of running
sequences, see [chapter 7](07-cues-and-sequences.md#update).)

## Edit, copy, move, delete, label

| To | Type | Or |
|----|------|----|
| Rename | `Label Preset 4.5 "Deep red"` | **Label**, tap tile |
| Copy | `Copy Preset 4.5 At 4.9` | **Copy**, tap tile, tap target |
| Move | `Move Preset 4.5 At 4.9` | **Move**, tap, tap (objects in the way shift one on) |
| Move several | `Move Preset 4.1 Thru 4.5 At 4.11`, `Move Preset 4.3 Thru At 4.20` (to the end), `Copy Preset 4.1 + 4.3 At 4.10` | **Move**, tap first, **Thru**, tap last, tap target |
| Delete | `Delete Preset 4.5` (`/force` if cues use it: they keep its values as hard values, as on MA3) | **Delete**, tap |
| Edit its values, phaser and settings | `Edit Preset 2.3` | hold tile, **Edit** |

A preset stays in its pool: `Copy Preset 4.5 At 2.1` is refused. Several
presets keep their spacing; see [several objects at once](11-command-line.md#every-pool-works-the-same).

## Store Default

MA3's Store Default changes what a fixture rests at when nothing controls it
(its default value), for the selected fixtures only.

1. Select the fixtures.
2. Give them the values that should become their defaults (encoder,
   `At`, or a called preset).
3. `Store Default`.

From then on those values are what Release, `At Default` and an idle fixture
go to. `Store Default /Remove` puts the selected fixtures back on their
type's defaults.

Typical uses: moving heads homing at Tilt 50 % so circles don't draw a
figure 8; a fixture's internal curve or mode channel that should not sit at
the type's default.

> Command line only; no window shows fixture defaults yet.

> **Not built yet (MA3 has):** Auto and Force Global preset modes, the short
> options `/S /G /U`, the Preset Mode Conflict pop-up, preset filters.
