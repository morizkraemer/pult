# 10. Controllers

Pult works with any MIDI controller, some HID devices, DMX input and game
controllers. Nothing is tied to one brand: you map controls to console
functions yourself. The engine (`pultd`) reads MIDI and HID, so controllers
plug into the machine that runs the engine.

| Kind | How it connects | Notes |
|------|-----------------|-------|
| MIDI | Any class-compliant device. Rescanned every 2 s, so hot-plugging works. | Profiles with feedback for Behringer X-Touch (motor faders, LEDs) and Akai APC mini mk2 (pad colours). Others work without feedback; faders pick up. |
| HID | Native Instruments Traktor Kontrol F1, over USB directly (no NI driver or MIDI mode). | Pad RGB feedback, 12-bit faders and knobs, Browse as an encoder, display. |
| DMX in | Art-Net or sACN universes into Pult. | Any channel can be a control. |
| Gamepad | Through the browser of the screen that takes keys and encoders. | |

## Input mapping

**Menu > Input mapping.** Left: input devices (online/offline). Middle: the
bindings. Right: the binding being edited.

1. Pick a **Console target**: **Fader exec** (executor fader by slot), **Button
   exec**, **Ring**, **Encoder** (encoder 1-6 or the *Focused value*), **Key**
   (any command key, such as Store, Clear, Go+, Next Step, Calc, Feature +), or
   **Master** (Grand master, Blackout, Page −, Page +, Page 1-8).
2. Move or press the control on the hardware (the **Learn** panel listens). Or **Bind a run** to bind a
   row of consecutive notes/CCs to consecutive targets in one go.
3. Set behaviour (absolute / relative encoder, feedback on or off, motor).

Executor targets are by slot on the current page, so a controller follows
the page. Bindings are stored in the show. **Reset to <profile> defaults**
(tap twice) restores a known device's default layout.

Command keys and encoders from a controller act on the screen set to
**Takes keys and encoders** (Input mapping, *This screen*; screen 1 by
default), so two open screens never run a key twice. Faders and executor
keys act in the engine and don't need it.

## Controllers: draw your controller, get strips

*Menu > Controllers* (a Pult addition; MA3 has fixed hardware and executor rows 101-401 instead). Draw the controller once and the Playbacks window takes its shape.

1. **+ New controller**: start from one Pult knows (Kontrol F1, X-Touch MC, X-Touch Compact, nanoKONTROL2, APC mini mk2), *Screen only*, or *Empty*. A plugged-in device is picked automatically; otherwise choose it under *Device*.
2. **Draw**: *Add a row of* 8 knobs / faders / keys, or pick a **+** tool and tap empty cells. Drag controls to move them, drag a box to select several.
3. **Learn**: *Learn in order* asks for every control without a message, top-left first: move each one on the hardware. With controls selected it learns only those.
4. **Sections**: *Find strips* turns every column that holds a fader or knob into a strip; the rest become extras, pads a pad grid. Or select controls and make a section from them (a knob bank that is not a strip, like the X-Touch Compact's 8 right-hand encoders).
5. **What it plays**: each strip plays one executor (strips 1-8 = executors 1-8 by default, set *executors* to start elsewhere). Each row of a strip plays either the strip's executor (a knob = its **Speed**, **Rate** or **Master**; keys = its keys 1-4; the fader = its fader) or **their own executors** (MA3 style: a row of knobs as executors 11-18). Knob banks play executors, the encoder bar or the focused value; pads the ring or fixed button executors; extras Page −/+, Grand master, Blackout, command keys …

Every change writes the bindings for that device (they show in *Input mapping*; changing the controller replaces only its own). Speed and Rate knobs scale the sequence's own speed and fade times (50 % = normal, x0 … x2) on top of its speed/rate masters.

While *Menu > Controllers* is open, the controller's input is paused (so
learning a control plays nothing); controls light up live in the drawing as
you touch them, and the selected ones blink on the hardware. Extras can play
any command key, encoders 1-6, the list cursor, pages, ring moves, executor
faders and keys. The **Kontrol F1** template comes with all its buttons on the
F1's default keys: Sync = Label, Quant = Move, Capture = Delete, Type =
Update, Size = Store, Browse button = Clear, encoder push = Calc.

**Lights**: controls light in their section's colour at four levels: faint =
in the section with nothing there, mid = assigned, full = playing. RGB pads
(APC mini mk2, F1) show the colour; one-colour buttons use brightness.

Knob bank and pad executors work like the others: **Delete**, **Store** or
**Edit** then a tap on a bank knob or pad, and right-click opens its
settings (a bank pad shows as one key, a bank knob as Knob).

**Playbacks window**: setting *Controller* (first controller, one by name, or *None* = executors 1-10 as before), *Display* = *Faders, knobs and keys* or *Labels only*: a slim bar (1-2 grid rows) with knob functions, name, cue, key names and level, so the rest of the screen stays free for Layouts. The window takes the
controller's shape: knob banks and pad grids over the strip columns are
drawn in those columns, above or below the executor as on the hardware, and
extras sit in a side column (tap = their key). Short windows switch to slim
labels by themselves instead of clipping. The playback bar follows the
controller too: its strips first, then the bank executors.

## The focused value

Tap an encoder tile (or a fader, cue time, MAtricks value) to make it the
**focused value**: a yellow frame, and a chip on the command line. A
hardware encoder bound to *Focused value* turns it; its push opens the
calculator. **Focus next / Focus prev** keys move the focus. On the F1 the
Browse encoder does this by default (Shift = fine).

An encoder mapped to **List cursor** browses the list or pool used last,
one row per tick; map a key (or the encoder's push) to **Cursor tap** to tap
the row under the cursor. **Cursor up / Cursor down** keys step it too. See
[List cursor](02-views-and-windows.md#windows).

> **Pult addition:** MA3 has no focused value and no list cursor.

## Controller ring (pad controllers)

Like Ableton's session box: a pad controller plays a movable block of
executors.

- In the *Button executors* (or *Playbacks*) window, a coloured box with a tag
  (for example "F1 ⠿") marks which executors the pads play.
- **Drag the tag** to move the box. Its position is saved with the show and
  follows the page.
- On faders, each pad column is an executor and each row one of its keys; the
  controller's faders follow the box's columns.
- **Shift** (F1) switches the pads between the ring and their own bindings:
  tap to latch, hold for momentary. The box is dashed while the pads are not
  on it.
- Ring size, colour and grid width are set per device in Input mapping.
- While a command is typed (Store, Label, Move…), a pad completes it with
  that executor instead of firing it.

> **Pult addition:** MA3 has no ring.

> **Not built yet:** scribble strips / display text, X-Touch encoder rings,
> 14-bit CC, binding PC keyboard keys to command keys (a keypad can type text
> into the command line instead).
