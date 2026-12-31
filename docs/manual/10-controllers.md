# 10. Controllers

Pult works with any MIDI controller, some HID devices, DMX input and game
controllers. Nothing is tied to one brand: you map controls to console
functions yourself. Controllers plug into either computer:

- **The screen's computer.** The screen that takes keys and encoders (Menu >
  Configure display > Controller keys go to) reads MIDI (Web MIDI) and USB HID (WebHID)
  controllers in its browser and forwards them to the engine, LEDs and motor
  faders included. Needs Chrome or Edge, opened over HTTPS
  (`https://<engine ip>:7443`, see Getting started); Safari has neither. MIDI
  devices are found by themselves after the browser asks once; for a USB
  controller such as the F1 tap **USB controller (F1)** in Menu > Surfaces
  once and pick it, and the browser remembers it.
- **The engine's computer.** `pultd` reads MIDI and HID plugged into its own
  machine too. If a screen forwards a device with the same name, the screen's
  copy wins and the engine ignores its own, so nothing acts twice when both
  run on one computer.

| Kind | How it connects | Notes |
|------|-----------------|-------|
| MIDI | Any class-compliant device. Rescanned every 2 s, so hot-plugging works. | Profiles with feedback for Behringer X-Touch (MC mode: motor faders, LEDs, encoder rings) and Akai APC mini mk2 (pad colours). Others work without feedback; faders pick up. |
| HID | Native Instruments Traktor Kontrol F1, over USB directly (no NI driver or MIDI mode). | Pad RGB feedback, 12-bit faders and knobs, Browse as an encoder, display. |
| DMX in | Art-Net or sACN universes into Pult. | Any channel can be a control. |
| Gamepad | Through the browser of the screen that takes keys and encoders. | |

Bindings name the device, so they work whichever computer reads it, as long
as the port name is the same there.

## Connecting a controller

**Menu > Surfaces** opens on the list of your surfaces, each controller
**Connected** or **Not connected**. A controller that is plugged in but has no surface yet is
listed there too: tap it to make one. What every control does is set on its
surface (see [Surfaces define the executors](#surfaces-define-the-executors)).

Motor faders stay where you leave them: Pult sends the motor the fader's
position when you let go or stop moving it. A fader that reports touch gets
the position of your hand while you move it too, so it doesn't run back to an
older level when you let go. On an X-Touch that reports touch, positions the motor passes on its way to a level Pult sent are
ignored unless your hand is on the fader.

**Touch** (a fader selected in *Menu > Surfaces*): for a touch-sensitive
motor fader without a profile, tap **Learn** and touch the fader; the note it sends
becomes its touch message. Pult then knows when your hand is on it and when you
let go (needed for the executor's **On release**). The X-Touch profile knows its
touch notes already.

**Page**: a control plays its executor on the current page, or always on one
page (**Page n only**). **Motor and lights**: *Auto* uses what the controller's
profile can do; *On* or *Off* sets it per control.

Page keys light up to show where your pages are. **Page −** and **Page +**
are lit when a page in that direction has executors, and dark (or dim,
where the controller can dim) when there is nothing that way. A **Page n**
key is lit on the current page and dim when its page has executors. Fixed
executors belong to every page and don't count. Surfaces are stored in the show.

Command keys and encoders from a controller act on exactly one screen,
like the one console in MA3. **Controller keys go to** in Menu > Configure
display shows which one (screen 1 by default); tap it on another screen to take
them over there. If several screens are set to it, the one where you turned it
on last acts.
A screen that connects or reloads never takes them from another one, and
when the acting screen closes, the next one takes over. So two open
screens never run a key or a turn twice, and the select encoder only turns
the value tapped on the acting screen. Faders and executor keys act in the
engine and don't need it.

If the acting screen has no command line (an encoder or playback screen,
Menu > Configure display), its command keys (Store, Clear, Please …), and
executor keys that finish a typed command, go to a screen that shows a
command line instead, so you can route the encoders to a small screen and
still press Store and Clear for the screen you type on. Encoders, knob
pushes and cue lists stay on the acting screen.

## Surfaces define the executors

*Menu > Surfaces* (a Pult addition; MA3's executor rows come from its
fixed hardware). Every surface you build here is a block of executors:
surface **n** has executors **n01-n99**, numbered in reading order (top to
bottom, left to right). Each control group is one executor, like MA3:

- a **key** (or pad) on its own,
- a **fader** with one key: the button right under it (else right above it),
- a **knob** with one key: the button right under it (else right above it).

A button links only when it sits directly next to the fader or knob. On
screen it stays where it is on the hardware: a button under a fader is drawn
under the fader, one above it above.

**Numbers run** (per surface): *In rows* (n01, n02 …), or *Per strip*:
every row of executors starts at a new ten, so a column keeps its last
digit (strip 3 = n03, n13, n23 …; up to 10 columns).

A show starts with **1 Faders** (10 faders with a key, 101-110) and **2
Buttons** (8 × 4 keys, 201-232). The same sequence can sit on several
executors (MA3 way), for example on a fader and on a button.

Tap a surface in the list to open it: its drawing, and beside it (under it on
an upright tablet) what you can set. With nothing selected that is the surface
itself (name, number, controller, numbering, groups, rings, delete), otherwise
the controls you selected. What doesn't apply is grey. A touch-only surface has
no controller settings, so you can build one on a tablet.

1. **New surface**: *On screen, touch only* (Button page, Fader bank, Knob row,
   or Empty to draw your own) or *For a controller* (Kontrol F1, X-Touch MC,
   X-Touch Compact, nanoKONTROL2, APC mini mk2, or Empty for another one). A
   plugged-in device is picked automatically; otherwise choose it under
   **Controller**.
2. **Draw**: pick **Knob**, **Fader**, **Button** … at the top, then tap an
   empty cell for one, or drag across empty cells for a row or a block (cells
   that are taken stay as they are). With **Select** you tap a
   control to set it, drag to move it, or drag a box to select several. With
   **Several** every tap adds a control to the selection or takes it out.
   Every control shows the executor it plays.
   A control can be several cells tall (**Height**, or drag its bottom edge),
   so a fader can sit next to a column of keys; its key moves with it.
3. **Fader or knob + key**: select a fader or knob and a key and tap **Link**:
   they become one executor, with a plain frame around them. **Split** takes
   them apart. **Links to keys** (nothing selected) undoes all of it.
4. **Group** gives colours: select controls that belong together (a knob
   row, a button page, the faders) and pick *New group*. Every group has its own
   colour (no two groups share one, and none looks like the executor or
   extras colour), in the drawing and on the controller's LEDs, not in
   Playbacks; executors in no group share one colour. With nothing selected you
   can rename, recolour (tap the swatch) or delete groups. The Kontrol F1 template
   comes with Knobs (knobs + top pads), Button page (middle pads) and Faders
   (bottom pads, faders, Stop).
5. **Plays**: *Its executor*, or something else, which makes the control an
   *extra* (purple): a command key, Page −/+, Grand master, Blackout, the
   focused value, encoders 1-5, the list cursor or ring moves. On a controller,
   **Also on screen** gives an extra a button in Playbacks and the playback bar
   too; on a touch surface it always has one.
6. **Preview** shows the surface as the Playbacks window and the playback bar
   draw it (*Controls* or *Labels*).
7. **Learn** (controllers): **Learn in order** asks for every control without a
   message, top-left first: move each one on the hardware. **Message** learns
   only the controls you selected. Learning a fader or knob also takes its
   travel (both ends, plus a 1 % margin), so a control that stops short of
   its ends still reaches 0 and full.
   An endless encoder may have to turn left and right before Learn takes it
   (Pult has to see how it counts); the X-Touch's are known from the first
   click.
8. **Turns** (how a knob or encoder counts) and **Range**: the change goes to
   every selected control. Tap **Range** and move each one to both ends, in any
   order, then tap it again; the ones you did not move keep their range.
   **Reset** goes back to the full range.
9. **LED ring** of knobs and encoders: how Pult reaches the LED ring around
   it. *Auto* takes what the device profile knows (the X-Touch in MC mode:
   Mackie V-Pot), *Value on its CC* sends 0-127 back on the knob's own CC
   (most other controllers; the device draws dot or fill itself), *Mackie
   V-Pot* sends CC + 32 with the ring mode, *None* sends nothing.

What a ring shows follows what the encoder does on its executor:

| Executor function | Ring |
|---|---|
| Master, Temp, X-Fade; grand master, group masters | Filled from the left: the level |
| Speed, Rate; speed masters, rate master | Lit from the centre: centre = normal, left slower, right faster |
| Turn set to keys (Go- / Go+ …) | One dot at the current cue's place in the sequence; each click flashes that side |
| Nothing assigned, Empty | Dark |

While the executor's key is held and the knob has a *Key held + turn*
layer, the ring shows that layer instead.

### Encoders mode (knobs turn the encoder bar)

One key switches chosen knobs from their executors to the programmer's
encoder bar, so you can set attributes from the hardware (MA3's encoders
under the screen always do this; Pult's knobs are executors too, so a
switch).

1. In *Menu > Surfaces*, select the knobs and set **In Encoders mode** to
   *Encoders 1-n, left to right* (or one *Encoder n* per knob). Knobs left on
   *Stays executor* don't change. *Select encoder* makes the knob the select
   encoder instead: it turns the value you touched last (an encoder tile, a
   fader, a Color picker fader), and its push opens that value's calculator.
   To switch a whole bank over, select all its knobs and pick *Encoders 1-5,
   left to right, the rest nothing*: knobs past the fifth get *Nothing* (they
   do nothing while the mode is on, ring dark). Then pick single knobs and
   change them, for example one to *Select encoder*.
2. Select a button and set **Plays** to **Encoders mode**. Tap = on until tapped again, hold = on while held. Its LED is
   lit while on.

While on, knob n turns encoder n of the encoder bar on the screen with
controller input on (the tiles of its current page, on the layer it is on).
Faders, pads and other knobs keep playing their executors. The rings charge
up when the mode turns on, then stay full; a ring blinks while its
attribute has a value in the programmer.

A knob's own key (the button linked to it in the same executor) opens that
encoder's calculator while the mode is on; pushing it again sets the value
(Please). A push that isn't linked to its knob keeps playing its executor.
Push twice quickly to switch every encoder between Coarse and Fine (the
encoder bar's RES; also on the select encoder and in the Color picker).

The **Kontrol F1** template, as surface 1:
knobs with the pad under them = 101-104, the other 12 pads = 105-116, faders
with the Stop button under them = 117-120 (the F1's own defaults use the same
numbers when it is surface 1). Pads and keys are both *buttons*: a pad is only
drawn differently, and a knob or fader takes the button under it either way.
On screen, a knob or fader and its button share one faint frame.
Its top buttons are extras on the F1's default keys: Sync = Label, Quant =
Move, Capture = Delete, Type = Update, Size = Store, Browse button = Clear,
encoder push = Calc, Shift = pads mode (ring), Browse = focused value.

Every change is sent to the engine at once and replaces only that device's
settings. Opening a show writes
them too, when they are out of step.

While a controller's surface is open there, its input is paused (so
learning a control plays nothing); controls light up live in the drawing as
you touch them, and the selected ones blink on the hardware.

**Lights**: executor controls light green, extras purple, at four levels:
faint = nothing there, mid = assigned, full = playing. Keys
that can't dim (X-Touch) are lit only at full and dark otherwise.

**Old shows** (from before surfaces) open with their executors removed
(reassign them) and their controller drawings turned into surfaces, plus
the Faders and Buttons surfaces.

### Turn functions (encoder left / right)

Like MA3's encoder handles, a knob executor can fire key functions when you
turn it instead of moving its value. In *Executor settings*, tap the knob
part (knob executors only; faders have none): below its functions, **Turn** has a **◀ Left** and a
**Right ▶** tile: tap one and pick *Value* (default, moves the value both ways) or any key function
(Go-, Go+, Top, Off, Flash, Select ...). For example Left = Go-, Right = Go+
steps through the cues. Each notch fires the function once.

**Key held + turn** (a Pult addition, no MA key needed) gives the same
knob a second layer while you hold its key, with its own Left and Right
(*Nothing* = no layer): for example turn steps cues, held moves the value. With a hold layer set, the key's press functions (Go, Toggle,
Off ...) fire when you let go of it, and not at all if you turned meanwhile;
Flash, Temp and Swap work as usual.

Turn functions need an endless encoder (relative MIDI, the X-Touch rings, the
screen knob: drag or mouse wheel, one step per notch). Knobs with an end stop,
like the F1's four knobs, always move the value.

### Playbacks window and playback bar

A **Playbacks** window shows one surface, in its shape: a new window asks
which one (setting *Surface*). *Display* **Auto** shows faders, dials and
keys when they fit, else slim labels (one tile per executor, drag a fader or
knob tile up/down to move it); or set *Controls*, *Labels* or *Display only* (label tiles with no keys or
knobs; wide tiles show the name left and the cue stack, next cue or value
right, per the executor's Display; a small grey mark after the level says whether it is a fader, knob or key). Extras set to *On screen*
sit where they are on the hardware (tap = their key). Executors holding the same
sequence get a rail in one colour. Wide windows with faders add B.O. and the
Grand master.

**Executor settings on a touch screen**: tap **Setup** on the right of the
Playbacks title bar (or above B.O. in the playback bar). While it is lit, every
executor gets a dashed frame and a tap opens its settings instead of
playing it; an empty one shows **+** and a tap opens a list under it with tabs
Sequences / Masters / Groups / Speed (type to filter) that
assigns to it. Tap Setup again
to play. Holding a fader's label or a knob
still (without turning) also opens them; a mouse right-clicks.

Each screen's **playback bar** shows a surface too: *Menu > Configure
display*, **Playback bar** picks the surface, **Bar display**
(Auto/Labels/Controls) and **Height** (1-4 rows of 64 px).

## The focused value

Tap an encoder tile (or a fader, cue time, MAtricks value) to make it the
**focused value**: a yellow frame, and a chip on the command line. A
hardware encoder bound to *Select encoder* turns it; its push opens the
calculator. **Focus next / Focus prev** keys move the focus. On the F1 the
Browse encoder does this by default (Shift = fine).

An encoder mapped to **List cursor** browses the list or pool used last,
one row per tick; map a key (or the encoder's push) to **Cursor tap** to tap
the row under the cursor. **Cursor up / Cursor down** keys step it too. While a dropdown list is open
(cue list, pickers), the Browse encoder moves through it and its push,
**Please** or **Cursor tap** picks. See
[List cursor](02-views-and-windows.md#windows).

**A pop-up borrows the executor that opened it.** When an executor's key
opens a list (Load, Goto), on the hardware or on screen, that executor's
own controls work the list while it is open: its knob (or fader) moves the
cursor one row per tick and its key picks the row. When the list closes
(pick, tap outside, Escape) they play the executor again. With a knob and
its push linked into one executor (Menu > Surfaces), push opens the list,
turn browses, push picks.

> **Pult addition:** MA3 has no focused value and no list cursor.

## Controller ring (pad controllers)

Like Ableton's session box: a pad controller plays a movable block of
executors.

- The ring moves on one surface: the Buttons surface (or the one set with
  **Moves on this surface** in *Menu > Surfaces*). In the *Button executors*
  window, or a *Playbacks* window on that surface, a coloured box with a tag
  (for example "F1 ⠿") marks which executors the pads play.
- **Drag the tag** to move the box. Its position is saved with the show and
  follows the page.
- **Shift** (F1) switches the pads between the ring and their own bindings:
  tap to latch, hold for momentary. The box is dashed while the pads are not
  on it.
- Ring size, colour and grid width are set per device in *Menu > Surfaces*
  (open the surface, nothing selected).
- **Moves on this surface** switched off on the ring surface switches rings off for
  the show: the pads then play their own surface's executors.
- While a command is typed (Store, Label, Move…), a pad completes it with
  that executor instead of firing it.

> **Pult addition:** MA3 has no ring.

> **Not built yet:** scribble strips / display text, X-Touch encoder rings,
> 14-bit CC, binding PC keyboard keys to command keys (a keypad can type text
> into the command line instead).
