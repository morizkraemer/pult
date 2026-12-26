# 3. Patch

**Menu > Patch.** Fixture types on the left, the patch table in the middle,
the universe map and the selected fixture's details on the right.

Patch changes are **staged**: nothing goes out until you press **Apply**, so a
typo never blacks out the rig. Apply sends everything at once (all or
nothing) and one **Oops** undoes it; **Discard** drops the draft. Conflicts
(two fixtures on the same channels, a taken fixture ID) turn Apply red and
block it.

## Get fixture types

**Add fixtures > Import from library** searches three sources:

| Source | What it is |
|--------|-----------|
| **Pult library** | Pult's own hand-made GDTFs, shipped with Pult (`fixtures/` in the repo), for fixtures that have none online. Now: Martin Rush MH 1 Profile Plus, Involight LED MH368ZW and ProFX60 (18 and 16 ch), Cameo LED Mini Quad PAR Can 8 W, generic LED Tube 1.5 m RGB x2 and RGBA x2 (two tubes per housing), generic 1-channel mirror ball motor (128 = stop), Eurolite LED PIX-16 QCL Bar (3, 4, 11, 21-1, 21-2 and 64 ch; 4 or 16 cells). |
| **Open Fixture Library** | Downloaded on demand and converted by Pult. |
| **GDTF Share** | Needs your own GDTF Share login (stored on the engine machine only). |

Search ignores spaces and punctuation ("mh1" finds "MH 1"). An imported type
is copied into the show, so the show works offline, and into the local
library folder, so the next show finds it without downloading.

**Import GDTF** takes a `.gdtf` file from disk. **New type by hand** builds a
simple type channel by channel.

**Remove type from show** takes the selected type out of the show. It works
only when no fixture uses the type: delete those fixtures or change their type
first, and **Apply**. **Oops** brings the type back. The type stays in the
library folder, so you can import it again.

## Patch fixtures

1. **Add fixtures**, pick type and mode.
2. Set **Count**, **First FID**, **Name** and **Patch at** (universe.address,
   e.g. `1.101`). Several fixtures are patched back to back.
3. **Apply**.

In the table, edit FID, name, mode, address, stage position, groups, and
**Pan invert** / **Tilt invert** per fixture. **Repatch** and **Unpatch** act on
the selected rows. Tap a free channel in the universe map to patch the
selected fixtures there.

**Reverse cells** (fixtures with cells only, a Pult addition) patches the cells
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

Open them with **DMX curves** in the Patch window's toolbar, or tap a
fixture's **Dimmer curve** tile. The panel shows:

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

Select a fixture in the Patch table and tap **Parameter list** (or tap the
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
> always stages), no Universe pool, no stage 3D in the patch. Fixture types
> converted from OFL may lack some channel sets.
