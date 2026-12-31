# 11. Command line reference

The command line takes MA3 syntax. Keywords are not case sensitive and take
MA3's short forms (`St` for Store, `Seq` for Sequence, `G` for Group…).
Names go in quotes, or without quotes at the end of a Label command.

**Syntax:** `[Function] [Object] [numbers] [At value] [/options]`

- A bare number is a fixture: `5 At 50`.
- `Thru`, `+`, `-` build lists: `1 Thru 10 - 4 + 12`.
- `At` gives a value or a target: `At 50`, `At Preset 4.2`, `At Executor 1.5`.
- An object with a dot is pool.number or page.slot: `Preset 4.2`, `Executor 2.5`.
- Tapping a pool tile, executor, view button or cue row types that object.

## Completion

While you type, the rest of the word stands faintly in the line itself: `St`
shows `ore` after it, for Store. Stored objects show their name: `Group ba`
shows `2 Back spots` after it, and Tab puts the number in. Nothing is suggested
before a word is started.

A word is grey while you type it and turns white once Pult knows it: a keyword or
its short form, a number, a name in quotes. A word that stays grey is not valid there.

- **Tab** or a tap on the faint text takes it.
- **Space** writes a short form out in full: `del` becomes `Delete`, `g` becomes `Group`.
- **Up** and **Down** step through the other matches.
- **Enter** runs the line; a suggestion you did not take is not part of it.
- **Escape** clears the line.

Up and Down go through the history while nothing is suggested. The macro editor
completes its lines the same way; there Escape only hides the suggestion.

> **Not yet:** layout, page, master and shape numbers, options and property names.

## Objects

| Keyword | Short | Example |
|---------|-------|---------|
| Fixture | `F`, `Fi` | `Fixture 1 Thru 10`, `301.3` (cell) |
| Group | `G`, `Gr` | `Group 2` |
| Preset | `P`, `Pr` | `Preset 4.3` (bare `Preset 3` = current feature group's pool) |
| Sequence | `Seq`, `Sq` | `Sequence 3` (also selects it) |
| Cue | `C`, `Cu` | `Cue 5`, `Sequence 2 Cue 5` |
| Executor | `E`, `Exec` | `Executor 1.5`, `Executor 5` (current page) |
| Page | `Pa` | `Page 2`, `Page +`, `Page "Band"` |
| View | `Vi` | `View 3` |
| ViewButton | `VB` | `ViewButton 1.4` (screen.button) |
| Macro | `Ma`, `Mac` | `Macro 2` (runs it) |
| Shape | `Sha` | `Shape 3` |
| Layout | `Lay` | `Layout 2` |
| Appearance | `Ap`, `App` | `Appearance 3` (opens the editor), `Assign Appearance 3 At Group 1`, `Assign Appearance 0 At Sequence 2` (removes) |
| Master | `Mas` | `Master 3.1` (speed masters only) |
| Attribute | `Att`, `Attr` | `Attribute "Pan" At 30` |
| FeatureGroup | `FG`, `Feature` | `Stomp FeatureGroup "Position"` |
| Select | `Sel` | `Select Sequence 3`, `Select Executor 1.5` |

## Functions

| Keyword | Short | Does | Examples |
|---------|-------|------|----------|
| Store | `St`, `Sto` | Store programmer into an object | `Store Cue 5`, `Store Preset 4.2 "Red"`, `Store Group 3`, `Store View 7`, `Store Page 3 "Encore"`, `Store Executor 5` |
| Store Default | | Programmer values become the selected fixtures' defaults | `Store Default`, `Store Default /remove` |
| Update | `Up`, `Upd` | Write programmer changes where they are stored | `Update`, `Update Cue 3`, `Update Preset 4.2`, `Update Executor 5` |
| Delete | `De`, `Del` | Delete | `Delete Cue 3 Thru 5`, `Delete Group 4`, `Delete Executor 1.5` (empties it), `Delete Step 2` |
| Label | `La`, `Lab` | Name | `Label Group 3 Front wash`, `Label Fixture 1 Thru 4 "Spot 1"` (numbers count up), `Label Executor 1.5 "Band"` (names its sequence) |
| Assign | `As`, `Ass` | Put an object somewhere | `Assign Sequence 3 At Executor 1.5`, `Assign Group 2 At Executor 9`, `Assign Master 3.1 At Executor 11`, `Assign View 4 At ViewButton 1.4` |
| Copy | `Co`, `Cop` | Copy | `Copy Cue 2 At 7`, `Copy Cue 1 Thru 4 At 11`, `Copy Sequence 1 Cue 1 Thru At Sequence 2 Cue 1`, `Copy Sequence 1 At 5`, `Copy Preset 4.2 At 4.9`, `Copy Group 1 + 3 At 10`, `Copy Group 1 At 8`, `Copy Executor 1.5 At 1.8`, `Copy Page 1 At 3`, `Copy Layout 2 At 4`, `Copy Layout 1.3 Thru 1.8 At Layout 2` (elements), `Copy Appearance 1 At 6` |
| Move | `Mo`, `Mov` | Move (objects in the way shift one on) | `Move Cue 2 At 2.5`, `Move Cue 1 Thru At 2`, `Move Sequence 1 Cue 3 At Sequence 2 Cue 1`, `Move Preset 4.2 At 4.9`, `Move Preset 4.1 Thru 4.5 At 4.11`, `Move Executor 1.201 At 1.101`, `Move Macro 1 At 5`, `Move MAtricks 3 At 6` |
| Lock / Unlock | `Loc`, `Unl` | Protect a view, preset or shape from Delete, Store and Move (MA3 Lock) | `Lock View 2`, `Lock Preset 4.1 Thru 4.6`, `Unlock Shape 2` |
| Edit | `Ed` | Open for editing | `Edit Cue 3` (blind edit), `Edit View 2` (view settings), `Edit Sequence 2` (cues and settings), `Edit Group 3` (its fixtures), `Edit Executor 1.5` (settings), `Edit Preset 2.3` (its values, phaser and MAtricks), `Edit Macro 2`, `Edit Shape 3`, `Edit MAtricks 3` |
| Go | `Go+` | Next cue | `Go`, `Go Executor 1.5`, `Go Sequence 3` |
| Go- | `GoBack`, `Back` | Previous cue | `Go- Executor 1.5` |
| Goto | | Jump to a cue | `Goto Cue 5`, `Goto Cue 5 Sequence 2` |
| Load | | Load a cue: the next Go (or Flash / Temp from off) starts there | `Load Cue 5`, `Load Sequence 2 Cue 5` |
| Off | | Turn off (or take a fixture out of the selection) | `Off`, `Off Executor 1.5`, `Off Fixture 3` |
| Pause | | Pause fades and triggers | `Pause Executor 1.5` |
| Fix | | Show an executor on every page (toggles) | `Fix Executor 1.105`, `Fix Executor 1.101 Thru 1.105 /on` |
| Learn | `Lea` | Tap tempo | `Learn Master 3.1`, `Learn Executor 1.11` |
| Speed1 | `Spee` | Speed master back to 60 BPM, fader in the middle; on a sequence executor its own Speed fader | `Speed1 Master 3.1`, `Speed1 Executor 1.201` |
| Rate1 | | Rate back to 1:1; alone = the rate master | `Rate1`, `Rate1 Executor 1.201`, `Rate1 Master 3.2` |
| Clear | `Clr` | Clear the programmer (selection, active, all) | `Clear` |
| Oops | | Undo the last show change | `Oops` |
| Release | `Rel` | Release value | `Release`, `Fixture 3 Release`, `Attribute "Pan" At Release` |
| Invert | `Inv` | Select the other fixtures of the selected groups | `Invert` |
| Align | `Ali` | Align mode, or cycle | `Align /`, `Align <`, `Align >`, `Align ><`, `Align <>`, `Align Off` |
| AlignTransition | `Alignt` | How Align spaces the values: Linear, Sinus, Slow, Fast (or 0 to 3), Next, Previous | `AlignTransition "Sinus"` |
| Block / Unblock | `Blo` / `Unb` | Restate tracked values / drop repeats (tracking sequences) | `Block Cue 5` |
| Cook | | Freeze recipe lines into fixed values | `Cook Cue 3`, `Cook Sequence 2` |
| Stomp | `Stom` | Stop phasers, hold their value | `Stomp`, `Group 2 Stomp`, `Stomp Attribute "Pan"` |
| Blind | `Bli` | Toggle Blind | `Blind` |
| Highlight | `Hi`, `High` | Toggle Highlight | `Highlight` |
| Freeze | `Frz` | Toggle Freeze | `Freeze` |
| Output | | All DMX output on or off, without asking (Pult's own keyword) | `Output Off`, `Output On` |
| Preview | `Prvw` | Show a cue blind | `Preview Cue 3`, `Preview` (end) |
| Set | | Change a cue or sequence property (MA3) | `Set Cue 3 Property "Assert" "X-Assert"`, `Set Cue 1 Thru 4 Release Yes`, `Set Cue 5 Break "Position + Color"`, `Set Sequence 2 Property Tracking Off`, `Set Sequence 8 "Priority" High`, `Set Sequence 1 Property "OffFade" 3`, `Sequence 1 Cue "OffCue" CueFade 3` (off fade), `Set Master 3.1 Property "BPMSource" "Link"` (or "Manual") |
| ProgTime | `PTime`, **Time** key | Programmer fade time | `ProgTime 2`, `ProgTime 0` |

### Every pool works the same

Groups, presets, sequences, views, macros, shapes, layouts, MAtricks and
appearances all take the same verbs: **Store**, call (just the object:
`Macro 3`, `Layout 2`), **Edit**, **Copy**, **Move**, **Delete** and
**Label**, typed or with Swipey. Copy onto a full slot asks first (Merge or
Overwrite where both make sense, else Overwrite). Move onto a full slot
shifts what is there one slot on. After a Move, what pointed at the object
follows it: layout elements, Layout windows set to a layout, cue lines, and
everything that wears a moved appearance.

**Several objects at once** (MA3): name them with `Thru`, an open `Thru`
(to the last object of the pool) or `+` / `-` lists, then `At` the first
target. They keep their spacing from there, and the whole thing is one
Oops step.

| Typed | Result |
|-------|--------|
| `Move Preset 4.1 Thru 4.5 At 4.11` | 4.1 to 4.5 land on 4.11 to 4.15 |
| `Move Preset 4.3 Thru At 4.20` | 4.3 and every colour preset after it |
| `Copy Group 1 + 3 At 10` | copies on 10 and 12 (spacing kept) |
| `Move Sequence 2 Thru 4 - 3 At 20` | 2 and 4 to 20 and 22 |

Thru only takes objects that exist; gaps stay gaps. A Move shifts what is
in the way on to the next free slots. A Copy onto full slots asks once
(Merge or Overwrite) for all of them; empty targets are just filled.
Presets stay in their pool. By touch: **Move**, tap the first tile, **Thru**
(or **+**), tap the last tile, then tap where they go.

A tap on an empty tile with nothing typed does nothing in every pool. To
fill one, press **Store** and tap it (or type `Store Macro 3`). **Edit** and a
tap (or `Edit Macro 3`) makes an empty object there and opens its editor.

## Values and timing

| Typed | Meaning |
|-------|---------|
| `At 50`, `Full`, `Zero`, `At Full` | Dimmer level |
| `At 0 Thru 100` | Fan over the selection |
| `Attribute "Tilt" At 50` | Another attribute |
| `At Default` | The fixtures' defaults |
| `At Preset 4.2`, `Preset 4.2` after a selection | Apply a preset |
| `Fade 3`, `Fade 0 Thru 2`, `Delay 1` | Individual times for the selection |
| `Cue 3 CueFade 0/5`, `Cue 3 Fade 0/5`, `Cue 3 Time 0/5` | Cue in/out fade |
| `Cue 3 CueDelay 0/2` | Cue in/out delay |
| `Phase 0 Thru 270`, `Phase Reset` | Phaser phase spread |
| `Master 3.1 At 50`, `Master 3.1 At BPM 120` | Speed master |
| `If Group 2` | Keep only fixtures also in group 2 |

## Selection grid and steps

| Typed | Meaning |
|-------|---------|
| `Down`, `Up` | Into the fixtures' cells (sub-fixtures) and back |
| `Grid 0 / 2`, `Grid 0 / 2 / 1` | Move the grid cursor (column / row / layer) |
| `Grid 0 Thru 3 / 1 Thru 2`, `Grid 0/1 Thru 3/2` | An area the next selection fills |
| `GridStore` | Keep how the cells are arranged for every fixture of this type |
| `Grid "New Line"`, `Grid "Append X"`, `Grid "None"` | How new fixtures are placed |
| `Next Step`, `Prev Step`, `Step 3`, `Step All` | Programmer steps |
| `Delete Step 2` | Remove a step |

## Options

| Option | With | Meaning |
|--------|------|---------|
| `/merge` | Store, Copy | Add to what is there |
| `/overwrite` | Store, Copy | Replace what is there |
| `/remove` | Store, Store Default | Take the programmer's attributes out |
| `/release` | Store Cue | Store release values for them |
| `/create` | Store | Only into a new object |
| `/cueonly` | Store Cue | Don't track into the next cue |
| `/skiptracked`, `/noskiptracked` | Store Cue | Skip values that already track in |
| `/dimmer` `/position` `/gobo` `/color` `/beam` `/focus` `/control` | Store Cue, Store Preset | Only that feature group (cue) or that pool (preset) |
| `/selective`, `/global`, `/universal` | Store Preset | Preset mode for this store |
| `/force` | Delete | Delete even if it is used |
| `/NoConfirmation` | Delete | Skip the confirmation pop-up (Delete Sequence) |
| `/on`, `/off` | Fix | Force on or off |
| `/swap` | Move Executor | Swap with the executor there |

## Keys

- Only one function keyword at a time: **Copy** after **Store** replaces it.
- **Assign** twice = **Label**.
- **Store** held = Store settings.
- **Oops** with something typed is backspace.
- **Clear** with something typed clears the line, otherwise clears the
  programmer.
- **Please** (Enter) runs the line.

## Macros

A macro is a list of command lines run one after another.

| To | Do |
|----|----|
| Make or edit | `Edit Macro 2` or `Store Macro 2`, then type lines in the editor |
| Run | `Macro 2` or tap its tile in the *Macros* pool |
| Wait inside a macro | a line `Wait 2` |
| Only type a line, don't run it | turn **Execute** off on that line; `Group 4 At` then sits on the command line until you tap a preset, or finish it and press **Please** |
| Rename, delete | `Label Macro 2 "Reset"`, `Delete Macro 2` |
| Stop a running macro | **Off** in *Running playbacks* |

Macros run on the screen, through the command line.

> **Not built yet (MA3 has):** Remove (Delete Delete), Paste, Exchange,
> EditSetting, Kill, Park, Knockout, SelFix, Call, Lua plug-ins, MA3's
> variables and `@` placeholders in macros, editable PC keyboard shortcuts.
