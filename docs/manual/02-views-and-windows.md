# 2. Views and windows

Pult's screen works like MA3's: a grid you fill with windows, stored as
views, recalled from view buttons.

```
┌───────────────────────────────────────────────┬──────┐
│                                               │ 1.1  │
│      user area: a square-celled grid          │ 1.2  │  view bar
│                                               │ ...  │
│                                               │ Menu │
├───────────────────────────────────────────────┴──────┤
│ command line                 ShCuts  Clear  Keys  ABC │
├──────────────────────────────────────────────────────┤
│ encoder bar                                          │
├──────────────────────────────────────────────────────┤
│ playback bar (a surface: executor faders and keys)   │
└──────────────────────────────────────────────────────┘
```

> **Differs from MA3:** the command line sits *above* the encoder bar, not
> below it.

## Windows

- **Add a window:** tap an empty grid cell (or drag across empty cells to
  draw its size). The Add window pop-up lists window types by tab as on MA3
  (Pools, Presets, Tools, More, All), each with an icon, in columns
  you read downwards. Pool icons have the colour of the pool's title. MA3's
  Data Pools and Pools are one Pools tab, A-Z, and there is no Common
  tab; **All** shows every window A-Z with a filter that also finds MA3's
  names (sMArt, Layout Viewer).
- **Move:** drag the title bar. **Resize:** drag the bottom-right corner.
  Windows never overlap; a window only grows into free space.
- **Settings:** tap the window's title tile. Each window type has its own
  settings (pool kind, columns, which sequence a sheet follows…). Each one is
  a cell with its value in large letters. What a tap does is the same in every
  settings page and editor: On/Off and two options (⇄) switch at once, more
  options (▸) open a list, a number opens the number pad, and a cell with
  nothing to choose is plain. Hold or right-click ⇄ to see both options in a
  list. Two sequences, surfaces or network cards always open the list, and a
  list of nine or more entries has a search field. **Delete**
  in the title row takes the window away.
  The settings pop-up, like most pop-ups, moves by its title bar if it covers
  what you want to see; it opens in its usual place again next time.
- **Save and load settings** (MA3 window preferences): **Save** in the title
  bar of a window's settings keeps them all under a name, on a 3D window
  the camera view too. Tap a saved name there to **Overwrite** or **Delete**
  it. **Load** puts saved settings into any window of the same type; they
  replace all its settings, and a window that is too small for them grows
  where there is room. They are part of the show, and New Show keeps them
  with **Views**.
- **Lock windows:** Menu > Configure display > Windows > **Lock** stops stray
  touches moving anything during a show.

Every window adapts to its size. Large windows show everything, medium ones
drop secondary columns, small ones keep only the essentials. The size that
counts is the share of the screen the window takes, not its pixels, so a window
keeps the same layout on a laptop, a touchscreen and a big monitor; a bigger
screen only draws it bigger. Only when the cells are much smaller than on a
1440 × 900 screen does a window step down to a smaller layout. Pools can be one
cell wide (min 1 × 2 or 2 × 1); names wrap onto two lines.

### Editors

Groups, presets, sequences, macros, MAtricks and executors all open their editor
in the same frame: `Edit Group 3`, or hold the tile and pick **Edit**. The title
cell has the pool's colour (tap the name to rename), the object's own settings
are cells beside it, and the big **X** or Escape closes it. The view behind goes
dark, while the command line and the encoder bar stay in use. On narrow screens
the two halves of an editor become two tabs.

### Window types

| Group | Windows |
|-------|---------|
| Programming | Fixture sheet, Layout view, Selection grid, MAtricks, Color picker, Features, Encoder bar (as a window) |
| Pools | Groups, Presets (one pool or *dynamic*, which follows the feature group), Sequences, Pages, Views, Macros, Shapes, Appearances |
| Cues | Sequence sheet, Tracking sheet |
| Playback | Playbacks (one surface), Button executors, Running playbacks, Masters |
| Phasers | Phaser editor, Shape editor |
| Tools | 3D, Command keys, Command line history, Clock |

Pool tiles are colour-coded by a title block in the pool's colour. Preset
tiles show a small picture of what they hold, as on MA3: a dimmer disc, the
colour (a disc, or bands for several colours), the position path, or the
gobo. Gobo pictures come from the fixture file (GDTF wheel slot pictures,
OFL gobo images) and also show in the encoder's function list and the
calculator's Channel sets; a gobo lights up in the preset's colour. Fixture
types imported before December 2026 need importing again to get them.

Every pool has a **Display** window setting: **Tiles** (default) or **List**,
one object per row with columns (a group's fixtures, a sequence's cues, its
running cue and executor). Pools always scroll: with empty slots shown, empty
rows keep coming below the last object as you scroll, like MA3's pools that
run to 9999.

**Pool action** (as on MA3): what a tap on a stored tile does while nothing
is typed. It belongs to the window, so one *Sequences* pool can select and the
one next to it can flash. A typed command (**Store**, **Delete**, **Label** …)
still takes the tile. When it isn't the pool's usual action, the title block
names it.

| Pool | Actions (first = usual) |
|------|------|
| *Sequences* | Select, Go+, Toggle, Flash, Temp, Off, Goto, Load (the last two open the cue list), None |
| *Presets* | At, SelFix / At (nothing selected: selects the fixtures the preset fits, the next tap calls it), None |
| *Groups* | Select, Toggle (a second tap takes the group out again), None |
| Other pools | their usual action, None |

**None** greys the tiles out: they can't be set off by accident. With **Flash**
and **Temp** the tile plays while you hold it, so it has no long-press menu and
doesn't scroll the pool.

> **Differs from MA3:** SelFix / Extract and an own action (Use Object Action) on other objects than presets
> are not built (a preset can have its own action:
> [preset editor](05-presets.md#preset-editor)); MA3's Presets pool starts on SelFix/At, Pult's on At.

**First index** (as on MA3): every pool window can start at another object
number than 1. Open the pool's settings (tap its title block), tap
**First index** and type the number, for example 41 for a Sequences
pool that shows your band's sequences 41 and up. The window starts there in
Tiles and in List display, and objects below it are not shown; typing 1 sets it
back. A list's search still finds every object.

**Search** (List display): type in the top half of the pool's header. A
number finds objects from that number on, words find names; ↑ ↓ move the
list cursor, Enter taps the object under it, Esc clears the search. Use it to put two windows of
the same pool side by side, each on its own range.

Scroll positions, list cursors and the open Menu page come back after a
reload (per screen, in this browser).

**List cursor** (Pult addition): every list (list pools, sheets) has a
cursor, a white frame on the row. The mouse wheel over a list moves it one
row per click, and tapping a row puts it there. A controller encoder mapped
to **List cursor** moves the cursor of the list used last, and the **Cursor
tap** key taps the row under it (see [chapter 10](10-controllers.md)). Tile
pools keep normal wheel scrolling.

**Selecting rows on touch** (Fixture sheet, Patch, Sequence sheet): one
finger taps or swipes across rows to select them, two fingers scroll the
list (as in MA3). The second finger can land anywhere over the list, on the
header or empty space too. A swipe starts selecting only after a short
moment (0.15 s) without a second finger, so putting two fingers down never
selects rows by accident.

### 3D

The rig in 3D, live: bodies, beams, colours, zoom, pan and tilt, worked out
from the DMX that goes out (MA3 **3D Viewer**). It only reads: it can't change
the output, and it draws only while you can see it. It gets every DMX frame, so
fast dimmer flashes show as they do on the lamps (about one frame later).
Strobe, pulse and random strobe run at the speeds in the type's GDTF file;
without one the 3D guesses 1 to 15 flashes a second. DMX only carries the
speed, so the flashes don't fall at the same moment as on the lamps.

Each fixture has the parts, lenses and 3D models of its GDTF file; a type
without them gets a simple shape in its real size. Gobos show in the beam and
on the floor when the type has gobo pictures, with index, rotation, shake and
wheel spin; two wheels work together. Prism and frost show too. Gobos are
always in focus, and there are no shadows.

A lamp with several lights (cells) shows each with its own colour, zoom, iris
and shutter, on the lenses its GDTF file names for it. A light the file calls
*Glow*, such as an LED ring around the lens, lights up but throws no beam.

- Drag moves the view. The right button, Shift or two fingers turn it; pinch
  or the wheel zooms. The view is kept with the window. **Reset** goes back to
  the whole stage seen from the audience.
- Tap a fixture to select it. **Lasso** on: dragging selects.
- **View**: **Fit** gets the whole stage in the picture and **Fit Selected**
  the selected fixtures, both from where you look now. **Front**, **Side** and
  **Top** turn to that side. **Store…** keeps the view you have under a name,
  in the show: it is then in this list in every 3D window (MA3 Camera pool).
  In Store, tap a stored name to overwrite or delete it.
- **Preview** appears in Blind and Preview: on shows what you prepare, off
  shows the stage (MA3 **Follow Preview**).

Window settings (≡), under the same headings as MA3:

- **Rendering**: **Beam** (light in the haze), **Spot** (light on surfaces) and
  **Ambient** (room light) change only the picture. On a small computer set
  **Pictures a second** to 30.
- **Label**: ID, name or both, on the selected or all fixtures.
- **Misc**: **Grid** keeps the 1 m floor grid of Setup visible;
  **Direction lines** show where fixtures point, also at dimmer 0;
  **Follow Preview** as above.

**Setup** (as on MA3) puts things in place. It works on the selected
fixtures, also when you select them in a sheet or the Groups pool:

1. **Place** hangs fixtures without a position in a row, 4 m up.
2. Drag them in 0.1 m steps (Alt: free). A drag moves in the plane you look
   at: **Top** for the floor plan, **Front** for sideways and up, **Side** for
   depth and up.
3. Or drag the numbers sideways: **X Y Z** in 0.1 m steps, **Rot X Y Z** in
   1° steps (Alt: finer). Several fixtures move together and keep their
   distances; the field shows how far they went. Tap a number to type it. With
   several fixtures, `-4 Thru 4` spreads them in selection order. **Spread
   evenly** makes even gaps between the first and the last.
4. **Grid** and **Circle** arrange two or more selected fixtures, in selection
   order (MA3 **Arrangement**). The picture shows it live; **Apply** keeps it as
   one step for Oops, **Cancel** puts them back. Fixtures without a position
   join in. Drag one of them to move them all.
   - **Flat**, **Front** or **Side**: which way it lies (MA3 Axis Group Type).
   - Grid: columns, rows and gaps; **Rows first** or **Columns first**;
     **Flip** starts at the other end.
   - Circle: radius, start angle and range (180 makes a half circle).
     **Radius delta** puts the last one that much further out, for a spiral.
     **Turn to center** turns the fixtures inwards, each further tap by a
     quarter more, then off.
5. **+ Floor** and **+ Box** add a floor, riser or wall. Tap one to pick it,
   then drag it or type its place, turn and size.

X goes to stage left (right, seen from the audience), Y upstage, Z up. At
rotation 0 a fixture hangs and shines straight down; Rot X 180 stands it on
the floor. **Beam** sets the beam angle of the whole fixture type, if its file
has none or a wrong one (two numbers with Thru for a zoom). Everything is part
of the show, and Oops undoes it.

> **Differs from MA3:** Grid is Pult's own setting; Arrangement has no Line (use Thru or Spread evenly); one stage, stored views are a list instead of a Camera pool, and the encoder bar does
> not move fixtures in Setup.

## Views

A view is the arrangement of windows on one screen, with every window's
settings.

| To | Do |
|----|----|
| Store a view | Hold a view button, or **Store** then tap a view button, or `Store View 7 "Busk"` |
| Recall a view | Tap its view button, or `View 7` |
| Put a view on a button | `Assign View 7 At ViewButton 1.3`, or type `Assign View 7` and tap the button |
| Move a view to another button | **Move**, tap its view button, tap the other button (a full button swaps with it), or `Move ViewButton 1.3 At 1.5`. **Copy** the same way puts the view on a second button. The view keeps its number |
| Renumber a view in the Views pool | `Move View 3 At 9`, or **Move** and tap two tiles in the Views pool. Its view buttons keep showing it, so the view bar looks the same |
| Rename | **Label** then tap the view button, or `Label View 7 "Busk"` |
| Clear a button | **Delete** then tap the view button (a locked view's button stays and just switches to the view) |
| Lock a view | View settings (`Edit View 7`, or Settings in the Views pool's long-press menu, or **Settings** at the top of Store view) > **Lock** at the top, or `Lock View 7` / `Unlock View 7` |
| Clear the screen | Tap an empty view button |

A `*` after the view name on its button means the screen was changed since
the view was recalled. A padlock after the button number means the view is
locked (MA3 Lock): it can't be deleted, stored over or moved until it is
unlocked.

New shows start with views 1 Program, 2 Playback, 3 Phaser, 4 Cues,
5 Tracking and 6 Shapes.

**Menu > Configure display** (per screen) shows a picture of the screen. Each
panel sits at its place with its own settings inside; tap a panel's name to turn
it on or off. Settings that don't apply right now turn grey. Opening the page on
one screen opens it on every screen (each with its own settings); closing it
closes it everywhere.

The row on top is for the whole screen:

- **This is**: the screen number.
- **Screen type** (like MA3's workspace screens 1-5 and letterbox screens 8-12):
  **Workspace** (windows on a grid plus bars), **Encoder screen** (the encoder
  bar fills it), **Playback screen** (the playback bar fills it) or **Both
  bars** (they share it, e.g. a small screen under the desk). The letterbox
  types turn header, view bar and command line off; tap them to switch them
  back on.
- **Scale**: 50 % to 150 % in steps of 10, draws everything on this screen
  smaller or bigger. Bigger leaves room for fewer cells and shorter windows, as
  on a smaller monitor. A window's own *Font size* comes on top. It works in the
  Pult app and on an iPad; in a browser on a computer it is grey, zoom there
  with Cmd + and Cmd − (Ctrl on Windows and Linux).
- **Pop-ups**: **This screen** or another screen number. Pop-ups this screen
  opens (with its keys, command line or the controllers it reads) then show on
  that screen: executor and sequence settings, the phaser editor, MAtricks,
  Color picker, Help, macro and appearance editors, and the Store / Copy /
  Delete questions. Pop-ups about this screen's own windows (Add window, window
  settings, Store view, Pages) stay, and so do lists, the calculator and the
  keyboard, which open next to what you tapped. With nobody on that screen the
  pop-up opens here. Useful for an encoder screen by the desk that should send
  its pop-ups to the big screen.

The panels:

- **Header**, **View bar**, **Command line**: on or off, in any mix. Without
  Header and View bar a small Menu key (the yellow cog) sits in the top right
  corner.
- **Windows**: **Lock** (no moving or resizing), **Clear** (takes all windows
  off) and the cells. They are as square as filling the screen allows (a few
  percent off, as on MA3). **Across** sets how many fit across; the rows follow
  from the height. **Auto** makes them about 60 px or more, at most 27 across.
  Views fit themselves to the grid of the screen they are called on; showing or
  hiding a bar never changes a view.
- **Encoder bar**: **Grand master** (off hides the Grand Master fader and B.O.)
  and **Height**: Standard (200 px) or 4-8 rows of 64 px. With both bars and no
  windows this is the divide; the playback bar takes the rest. The bar's two key
  rows grow with it (up to 80 px), the encoders get what is left.
- **Playback bar**: **Surface** (which one it shows), **Shows**
  (Auto/Labels/Controls/Display only), **Page keys** and **Height** (1-4 rows).
  Page keys is where Setup and the page selector sit: a column at the left of
  the bar, a strip over it (**Top**), or **Off** (no room taken; hold any
  executor for Setup).
- Beside the bars, when both are on: **Order** swaps which one is on top.
  **Take turns** shows one at a time, at one height (3-5 rows): the **Encoders**
  / **Playbacks** keys on the command line switch (both on = both bars),
  selecting fixtures shows the encoders, an empty selection the playbacks.

Menu, ShCuts, Keys and ABC sit in the header; without a header they go back
under the view bar and onto the command line.

> **Differs from MA3:** MA3 opens a pop-up on the screen it came from; Pult
> can send it elsewhere (Pop-ups). A view covers one screen; multi-screen views and views
> on executors are not built. Views live in the show, not in a user profile.

## Menu

The **Menu** key (the yellow cog in the header) opens full-screen setup pages in MA3
order: **Backup**, **Patch**, **DMX**, **Surfaces**, **Keyboard shortcuts**,
**Configure display**, **Devices**, **Help**. The encoder bar and
playback bar hide while the Menu is open; the command line stays. Store settings
(hold **Store**) and the lock (padlock in the header, **F9**) are pop-ups, not Menu
pages, as in MA3.

## Command line

Type MA3 syntax (see [chapter 11](11-command-line.md)) and press Enter or
**Please**. Keys and taps on screen objects add words to the line, exactly as
on MA3: **Store**, then a tap on a pool tile, stores into it.

- **ShCuts** (left of Clear, or **F10**) switches keyboard shortcuts on and
  off. See [Keyboard shortcuts](#keyboard-shortcuts).
- **Clear** (left of Keys) is the real Clear key: one press clears the
  selection, the next the active values, the next everything. It stays lit
  while there is something to clear.
- **Keys** opens the command keys pop-up: a numpad on the right and, on the
  left, the **Keys** page (objects, functions, modes) and the **Options** page
  (`/Remove`, `/CueOnly`, filters, Block, Unblock, Release, Invert, Align,
  Fade, Delay, If). It floats above the command line and stays open.
- **ABC** opens the on-screen keyboard for typing names.
- The *Command keys* window is the same keys as a window you can place.
  Tap ≡ on it to choose what it shows. *Full keypad*: every key, on tabs when
  the window is low. *Chosen keys*: only the keys you tap on there, without
  tabs, sized to fill the window at any size down to one cell (one row high, ≡
  sits on the left instead of a title bar). Both belong
  to that window and are stored with the view.
- Only one function keyword sits on the line at a time: pressing **Copy**
  after **Store** replaces it. **Assign** twice gives **Label** (MA3).
- Hold **Store** to open the Store settings.

## Keyboard shortcuts

With a PC keyboard, **ShCuts** on the command line (or **F10**) switches what
the letter keys do, like MA3 onPC:

- **Off** (white): the keyboard types on the command line, `Store Cue 5`.
- **On** (yellow): shortcut keys press command keys or run commands. The empty command line lists them.

The defaults:

| Key | Does |
|-----|------|
| **S** | Store (hold about a second: Store settings) |
| **C** | Clear (closes a pop-up or empties a typed line first, then the three Clear steps) |
| **D** | Delete |
| **L** | Label (then tap an object to name it) |
| Numbers, `.` `+` `-` Space | Type on the command line as before: **S** **5** Enter = `Store 5` |
| Enter, Backspace, Esc, ↑ ↓ | Please, delete a character, empty the line, history |
| Other letters | Nothing (unless you bind them) |
| Shift + letter | Types the letter anyway (unless you bind it) |
| Ctrl / ⌘ combos | Left to the browser |

While a name pop-up, the calculator, Store settings or any other text field
has the typing, shortcuts pause and **ShCuts** turns red; typing goes into
that field. The setting is kept per browser and starts off. On a phone the
button is hidden (F10 still works with a keyboard plugged in). A controller
button can toggle it too: select it in *Menu > Surfaces* and set **Plays** to
**Key · Shortcuts**.

### Your own shortcuts

Menu > **Keyboard shortcuts** (or hold / right-click **ShCuts**) shows your
keyboard with what each key does.

1. **Tap a key**, or press it. For a Shift + letter tap **Shift** first, or press
   both. Esc, Tab, Caps and F10 can't be used.
2. **Pick what it does** below: a command key, on the same pages as the Keys
   pop-up (**Keys**, **Options**, **Number pad**), one of the controller keys under
   **More** (Help, Calc, Next Step), or your **Own command**, such as
   `Go+ Executor 1.101`. With **Run at once** off, the text goes on the command
   line for you to finish (`Group 1 At` …).

It counts right away. **Does nothing** clears the key, **Load defaults** (two
taps) brings back only S C D L. While the page is open, keys pick a key there
and don't fire. If the letters in the picture aren't where they are on your
keyboard, press one that is wrong (Y or Z): the picture changes between the US
and the German layout.

Binding a number, Enter or Backspace means it no longer types while
shortcuts are on. The list is saved with the show; on/off is per browser.

**Differs from MA3:** MA3 keeps shortcuts in the user profile, under Menu >
Preferences and Timings, has Import/Export, and Shift is the MA key. Pult
keeps one list per show and Shift + an unbound letter types the letter.

## Encoder bar

The bar under the command line edits the selected fixtures. See
[chapter 4](04-selection-and-programmer.md#encoder-bar). Each tile:

- **Drag the ring** to turn it on screen.
- **Tap** the tile to make it the *focused value*, the one a hardware browse
  encoder turns.
- **Double tap** for the calculator.
- **RES** switches coarse and fine; **Readout** switches Natural, percent and DMX.

> **Differs from MA3:** on MA3 a tap opens the calculator. In Pult a tap
> focuses the value (for the hardware encoder) and a double tap opens the
> calculator.

## Calculator

Every number field opens a calculator pop-up when tapped: cue times, fader
values, MAtricks, encoder tiles. It has the numpad, Thru, `+/-`, `%`, Full,
Half, Zero and ready values for the attribute (specials, presets that hold it,
channel sets such as gobo names). Cue fade fields have a `/` key for split
times like `0/5`.

`+/-` (or `-` on a keyboard) flips the number at the cursor, so it can come
before or after the digits: `40` then `-` gives `-40`. After Thru it only
changes the second number: `40 Thru -40`.

## On-screen keyboard

Name fields and the command line's **ABC** open Pult's QWERTY keyboard. It
floats over the desk and never moves it: drag it by its title bar, which also
shows what you are typing, and it stays where you put it. If it would cover the
field you tapped, it moves out of the way. **OK** (or Enter) takes what you typed
and puts it away; a command that fails keeps it open to correct the line. **✕**
puts it away without that. It comes in Full
and Compact sizes (the size key), sits inside the Label pop-up when compact, and
can be hidden when a real keyboard is attached. ÄÖÜ and symbols are on layer
keys. Number fields open the calculator instead.

## Swipey: press and hold on a tile

Hold a pool tile and slide onto
one of the keys that appear around your finger, then let go: **Assign, Store,
Edit, Copy, Label, Move, Delete, Settings**. Copy, Move and Assign then wait for
a tap on the target.

There are four ways to **Edit** a tile, and all do the same: **Edit** in this
menu, the **Edit** key and a tap, a right-click with a mouse, or two fingers
(hold one finger on the tile, tap anywhere with a second, let go of both; a
second finger on an executor plays it instead). Edit opens the object's editor
or settings; a layout is selected. Groups and pages have no editor yet.

On an empty tile, Edit makes an empty object first, whatever is selected or in
the programmer, and then opens it.

Executors have no Swipey: hold an executor to turn on Setup mode (then tap it
to open its settings), or right-click it to open its settings straight away.

## Colours

Yellow = selected, red = programmer values, green = running.

## Appearances

An appearance is a look for a tile: a background colour and a symbol. Make
them in the *Appearances* pool (Add window › Pools). Press **Store** and tap an empty slot, or
type `Appearance 3`, to open the editor. Tap the name to change it. Along the top sit Image mode
(Stretch, Bar, Crop, Tile, Center), Rotation, Mirror and **Revert**. The left
side previews the look on tiles, the right side switches between:

- **Background**: colour with alpha (transparent by default).
- **Image**: 294 built-in symbols in groups (fixtures, beams, attributes,
  effects, moves, MAtricks, align and selections, playback, atmosphere and
  general icons) with **Find**.
- **Image colour**: the colour of the symbol, once an image is picked.

Changes show at once; **Revert** undoes them.

Give an appearance to a group, preset, sequence, cue, MAtricks, page, macro,
view or layout:

- `Assign Appearance 2 At Group 1` (short form `Ap`), or `Assign Appearance 2`
  and tap the object. `Assign Appearance 0 At …` takes it off.
- The **Appearance** field in Sequence settings, the *Appearance* column and
  cue tile in the *Sequence sheet*, and Look › Appearance on a Layout
  element.
- A single Layout element by its address, shown in the element editor's
  header: `Assign Appearance 7 At Layout 1.5` (element 5 of layout 1), also
  `Layout 1.5 Thru 1.8`. Put two such lines in macros to swap an element
  between an "off" and a "lit" look.

Executors show their sequence's appearance. Selected and running stay
readable over a look: a 2 px yellow or green outline and coloured text.

> **Differs from MA3:** only built-in symbols, no Images pool for your own
> pictures yet. `Assign Appearance 0` is a Pult addition. New shows start
> with an empty pool.
