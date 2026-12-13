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
