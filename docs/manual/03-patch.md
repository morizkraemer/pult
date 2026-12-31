# 3. Patch

**Menu > Patch.** The left third is where you work: the list of fixture types,
which turns into the form for new fixtures when you tap a type, or the details
of the fixtures you selected. The right two thirds show the patch
in two tabs: **List** (every fixture) and **Diagram** (one universe as a picture).

Patch changes are **staged**: nothing goes out until you press **Apply**, so a
typo never blacks out the rig. Apply sends everything at once (all or
nothing) and one **Oops** undoes it; **Discard** drops the draft. Conflicts
(two fixtures on the same channels, a taken fixture ID) turn Apply red and
block it.

## Get fixture types

With nothing selected, the left side lists the fixture types. Types the show
already has are folded under **In this show** (a search that finds one unfolds
it), the rest is under **Add from library**. The dropdown beside the search
picks the source:

| Source | What it is |
|--------|-----------|
| **Pult library** | Pult's own hand-made GDTFs, shipped with Pult (`fixtures/` in the repo), for fixtures that have none online. Now: Martin Rush MH 1 Profile Plus, Involight LED MH368ZW and ProFX60 (18 and 16 ch), Cameo LED Mini Quad PAR Can 8 W, generic LED Tube 1.5 m RGB x2 and RGBA x2 (two tubes per housing), generic 1-channel mirror ball motor (128 = stop), Eurolite LED PIX-16 QCL Bar (3, 4, 11, 21-1, 21-2 and 64 ch; 4 or 16 cells), Eurolite LED TMH-W375 Matrix (11, 22, 109 and 122 ch), Eliminator Lighting Stryker Max (26 and 20 ch; ring as its own cell), Showtec Phantom 180 WashFX (28, 34 and 95 ch; ring as one cell or 24 pixels). |
| **Open Fixture Library** | Downloaded on demand and converted by Pult. |
| **GDTF Share** | Needs your own GDTF Share login (stored on the engine machine only). |

Search ignores spaces and punctuation ("mh1" finds "MH 1"). Tapping a type
copies it into the show, so the show works offline, and into the local library
folder, so the next show finds it without downloading.

**Import .gdtf file** takes a file from disk. **Log in to GDTF Share** saves
your login; after that the key shows your user name, and tapping it lets you
change the login or log out.

**Remove**, beside a type under **In this show**, takes it out of the show. The
key is there only when no fixture uses the type: delete those fixtures or
change their type first, and **Apply**. **Oops** brings the type back. The type
stays in the library folder, so you can add it again.

## Patch fixtures

1. Tap a type on the left. The list turns into the form for new fixtures.
2. Set **Name**, **Mode**, **Count**, **First FID** and **Patch at**
   (universe.address, e.g. `1.101`; empty = unpatched). Several fixtures are
   patched back to back. **Please** in the calculator, or Enter on the name,
   goes on to the next field.
3. If you need them, set **Invert** (Pan, Tilt), **Reverse** (Cells) and the
   **Dimmer curve**. Only what the mode has is shown.
4. **Add**, then **Apply**. **Cancel** goes back to the types.

Select fixtures in the list or the diagram to see and change their details on the
left: name, FID, patch, type, mode, **Invert** (Pan, Tilt), dimmer curve and
parameter list. A lit key means on; with several fixtures selected, "mixed"
means they differ. **Repatch**, **Unpatch**, **Change type** and **Delete**
under the list and the diagram act on the selected fixtures. **New fixtures…** goes back to the
types.

### Changing a Fixture ID

Tap **FID** and type the new number (several fixtures count up from it), then
**Apply**. Everything stored for the fixture goes with it: groups, presets,
cues, layouts, the programmer and cues that are running. A number already in
use is refused; to swap two, move one to a free number first and Apply once at
the end. **Oops** undoes it. Two things keep the number you wrote: macro lines
(`Fixture 31 At 50`), and other show files, which import by Fixture ID.

### Position on the stage

**Pos** (metres) and **Rot** (degrees) of the selected fixtures say where they
hang in the [3D window](02-views-and-windows.md#3d), as in MA3's patch columns.
With several fixtures, `-4 Thru 4` spreads them. **Off the stage** in the
calculator takes them out of the 3D window. Apply as usual; moving fixtures in
the 3D window changes the same numbers at once.

### Diagram

The **Diagram** tab shows one universe over the full height, 32 channels to a row
(16 in a narrow window); the arrows at the top change the universe. Each bar is
one fixture with its FID and name and, where there is room, what each channel
does (Dim, Pan, R …; "fine" is the second channel of a 16 bit pair). Bright yellow is
what you have in hand (the new fixtures or the selection), dark yellow is
staged and not applied yet, red is an overlap.

- **Drag** the new block, a fixture or the whole selection to move it.
- **Tap a free channel** to set where the new fixtures start, or to patch the
  selected fixtures there.
- **Tap a fixture** to add it to the selection or take it out, **double tap**
  for the whole block it sits in. The selection is the same in both tabs.

**Reverse: Cells** (fixtures with cells only, a Pult addition) patches the cells
the other way round, for a bar hung the other way: cell 1 goes out on the last
cell's channels. Cell ids, selections and effects stay as they are; only the
output changes, like Pan invert. The unfolded cell rows show each cell's
address.

From the command line (staged in the draft too):

```
Fixture 301 Patch 1.15        patch fixture 301 at universe 1, address 15
Fixture 1 Thru 10 Patch 2.1   back to back from 2.1
Fixture 5 Patch -             unpatch
```

These land in the Patch draft; open Patch and press **Apply**.

## Cells (multi-instance fixtures)

A fixture with several instances (LED bars, Sunstrip lamps, pixel heads) has
**cells**: fixture 301 has cells 301.1, 301.2 … Select them like fixtures:
`301.3`, `301.1 Thru 301.5`, `301.1 Thru 5`. A value given to the fixture goes
to the fixture's main instance if it has that attribute, else to all its
cells. Group masters on 301 scale its cells.

In the **Fixture sheet** and the **Patch** list a fixture's cells are
**folded** under it by default, like MA3: tap the arrow left of the name to
unfold them (the number beside the name says how many cells it has, and
"3/16" how many of them are selected). A folded row shows the cells' values
in the columns only cells have: one value, or lowest–highest in italics. The
Fixture sheet's title bar key **Unfold all** / **Fold all** opens or closes
every fixture; the window remembers what is unfolded. Window setting
**Sub-fixtures: Hide** leaves the cells out altogether (MA3 Hide Subfixtures).

## DMX curves

> MA3 Patch > DMX Curves.

A DMX curve reshapes an attribute's output on the way to DMX. Curves change
output only; the programmer, presets and cues keep their values.

Open them with the **DMX curves** tab on the left, or tap a selected fixture's
**Dimmer curve**. The panel shows:

- the **curve pool**: Linear, Square, Inverse square and S-curve come with
  every show; **+ New** adds your own. Each tile shows its shape and how many
  fixtures or fixture types use it. A curve that goes down somewhere
  (not monotonic) is flagged.
- the **graph** with a probe slider: "Fader 50 % → DMX 64 (linear 128)".
- tiles for **Name**, **Shape** (Linear, Square, Inverse square, S-curve,
  Custom points), **0 stays dark** (a dimmer at 0 sends DMX 0 even with a
  Min set), **Min · DMX**, **Max · DMX**, and **Delete curve**.

To use a curve, select fixtures in the Patch table, pick the attribute
(Dimmer by default) and tap one of:

- **Fixture n / n fixtures**: these fixtures only. Staged with the rest of the
  patch, so it takes effect on **Apply**.
- **All *type* · *mode***: every fixture of that type and mode, at once.
- **Linear**: clears both, back to straight output.

A fixture's own curve wins over its type's. The Patch table's **Dimmer curve**
column shows which curve each fixture uses; "(type)" in grey means it comes
from the fixture type. Pool and type changes are instant and Oops undoes
them.

> **Differs from MA3:** no command line keyword for curves yet; assign them
> in the Patch window.

## Fixture defaults (Store Default)

What a fixture goes back to when nothing controls it comes from its type.
To change it for some fixtures (for example heads that should rest at Tilt
50 %, or a fixture's internal dimmer curve channel set to Linear), see
[Store Default](05-presets.md#store-default).

### Parameter list

Select a fixture in the Patch table and tap the **Parameter list** tab (or tap the
**Own defaults** cell of a selected row). Like MA3's Patch > Parameter List,
it shows one row per attribute and unit: DMX address, the type's default, the
fixture's own **Default** and the **Default preset** it came from (when
`Store Default` took it from a called preset). The Patch table's **Own
defaults** column shows which fixtures have any.

- Tap a Default to type one (percent, degrees for Pan and Tilt).
- **Reset** puts one attribute back on the type's default; **Reset all to
  type defaults** does every attribute of the selection.
- With several fixtures of one type and mode selected, a change goes to all
  of them. Changes are staged like the rest of the patch: press **Apply**.

> **Differs from MA3:** the default keeps the value the preset gave when you
> stored it; editing the preset later does not change the default. Deleting
> the preset keeps the value and drops the link.

> **Differs from MA3:** no DMX tester, no Patch "Live patch" mode switch (Pult
> always stages), no Universe pool, one stage. Fixture types
> converted from OFL may lack some channel sets.
