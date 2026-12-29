# Pult fixture library

Our own GDTF files for fixtures that have no good type anywhere else (not from
the manufacturer, not on GDTF Share, not in the Open Fixture Library). They are
built into the engine, so they work offline. In Pult they show up in
Patch > Add fixtures > Import fixture type… with the source tag **Pult**, next
to the machine's local library, Open Fixture Library and GDTF Share.

| Fixture | File | Rev | Tested on hardware |
|---|---|---|---|
| Martin RUSH MH 1 Profile Plus | `martin/Martin@Rush_MH_1_Profile_Plus.gdtf` | 3 | no |
| Involight LED MH368ZW | `involight/Involight@LED_MH368ZW.gdtf` | 1 | no |
| Cameo LED Mini Quad PAR Can 8 W (CLPSTMINIQ8W) | `cameo/Cameo@LED_Mini_Quad_PAR_Can_8W.gdtf` | 1 | no |
| Generic LED Tube 1.5m RGB x2 (two tubes per housing) | `generic/Generic@LED_Tube_1.5m_RGB_x2.gdtf` | 1 | no |
| Generic LED Tube 1.5m RGBA x2 (two tubes per housing) | `generic/Generic@LED_Tube_1.5m_RGBA_x2.gdtf` | 1 | no |
| Involight ProFX60 | `involight/Involight@ProFX60.gdtf` | 1 | no |
| Generic mirror ball motor, 1 channel (128 = stop) | `generic/Generic@Mirror_Ball_Motor_1ch.gdtf` | 1 | no |
| Eurolite LED PIX-16 QCL Bar (51930356, 16 x 4 W RGBW) | `eurolite/Eurolite@LED_PIX-16_QCL_Bar.gdtf` | 1 | no |
| Eurolite LED TMH-W375 Matrix (51785931, 25 x 15 W RGBW) | `eurolite/Eurolite@LED_TMH-W375_Matrix.gdtf` | 1 | no |
| Eliminator Lighting Stryker Max (6 x 40 W RGBW with LED ring) | `eliminator-lighting/Eliminator_Lighting@Stryker_Max.gdtf` | 1 | no |
| Showtec Phantom 180 WashFX (40002, 180 W RGBL with 24-pixel ring) | `showtec/Showtec@Phantom_180_WashFX.gdtf` | 1 | no |

`library.json` is the manifest and the source of truth; this table is only an
overview.

## Layout

```
fixtures/
  library.json                      manifest: one entry per fixture
  <manufacturer>/<Manufacturer>@<Name>.gdtf
  <manufacturer>/make_<name>_gdtf.py   script that builds the .gdtf (if any)
```

File names follow GDTF Share's `Manufacturer@Fixture_Name.gdtf`.

## Adding a fixture

1. **Check first** that no usable type exists: search GDTF Share (manufacturer
   uploads first), the Open Fixture Library, and QLC+'s fixture folder. If one
   exists, use it from Pult's library window instead.
2. **Get the manual** with the DMX protocol table, and note its revision. Every
   channel, range and default comes from it.
3. **Write the GDTF** (GDTF 1.2). Prefer a small Python generator next to the
   file (see `martin/make_rush_mh1_profile_plus_gdtf.py`) over editing XML by hand: the protocol
   reads like the manual's table and the file can be rebuilt. Rules:
   - one `DMXMode` per mode in the manual, named like the manual;
   - use GDTF attribute names (`Dimmer`, `Pan`, `Color1`, `Gobo1`,
     `Shutter1Strobe` …) so every console maps them;
   - fixtures with several lamps or pixels: one geometry per lamp (or a
     `GeometryReference` per pixel), so they become cells (`301.1` …);
   - wheels with slot names and colours; gobo pictures if you have them;
   - a fresh `FixtureTypeID` UUID per fixture, kept across revisions;
   - a `Revision` entry saying what changed;
   - say "Unofficial, made for Pult" in the description.
4. **Add an entry to `library.json`**:
   - `id`: the Pult type id the file imports as (`manufacturer/name`, slugs of
     the GDTF `Manufacturer` and `LongName`); the test tells you if it is off;
   - `manufacturer`, `name`: as Pult shows them (GDTF `Manufacturer`, `LongName`);
   - `file`, `generator`: paths inside `fixtures/`;
   - `revision`: starts at 1;
   - `date`, `author`, `based_on` (manual and revision), `why` (why our own);
   - `verified.hardware`: `"yes"`, `"partly"` or `"no"`; `checked`: what
     was checked and how; `open`: what still needs checking;
   - `changes`: one line per revision, starting with the revision number.
5. **Test**: `cargo test -p pult-library`. It imports every file, checks the id,
   name and manifest. Also open it in Pult (patch it, move every attribute) and,
   if you can, in another GDTF reader (`pip install pygdtf`).
6. **Commit** the `.gdtf`, the generator and `library.json` together.

## Changing a fixture

Edit the generator, rebuild the `.gdtf`, bump `revision` by one and add a line
to `changes`. Pult then offers the new revision ("New revision · tap to
update") on machines that have the old one. Shows keep their own copy of a
type, so an update only reaches a show when someone adds it again.

## Testing on a real fixture

When a fixture has been run from Pult on the real thing, set
`verified.hardware` to `"yes"` (or `"partly"`), move what was checked from
`open` to `checked`, and say who tested it and when. Until then Pult shows
"not yet tested on a real fixture" next to it.
