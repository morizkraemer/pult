# 1. Getting started

## What Pult is made of

| Part | What it does |
|------|--------------|
| `pultd` | The engine. Holds the show, plays cues, sends DMX 30 times a second over Art-Net and sACN, reads MIDI and HID controllers. Runs headless, for example on a server. |
| The UI | A web page served by `pultd`. Every browser that opens it is a **screen**. Several screens can run at once (touchscreen, laptop, tablet). |

Only the engine ever sends DMX. If a screen crashes or loses its network, the
stage keeps its look.

## Start Pult

From the repository folder:

```sh
./dev.sh                 # builds what changed and starts pultd
```

Then open <http://localhost:7400>. From another device use the machine's IP
address, for example `http://192.168.178.20:7400`.

Useful variants:

```sh
./dev.sh --hot                               # UI with hot reload on :5173 (for UI work)
./dev.sh -- --artnet-dest 192.168.178.50     # anything after -- goes to pultd
./dev.sh -- --fresh                          # ignore the autosave, start from the saved show
./dev.sh -- --show "BHF"                     # open the show called BHF
```

`pultd --help` lists every option. The most used ones:

| Option | Meaning |
|--------|---------|
| `--show <name>` | Show to open (default "Pult"). |
| `--shows <dir>` | Folder with the show files (default `shows`). |
| `--fresh` | Start from the latest saved version, not the autosave. |
| `--fps <n>` | Output rate, default 30 Hz like MA3 (up to 60). |
| `--artnet-dest <ip>` | Send Art-Net to this node, overriding the show's routes. |
| `--no-sacn` | Don't send sACN. |
| `--tls-cert`, `--tls-key` | Your own HTTPS certificate. Without them Pult makes a self-signed one in `certs/`. |
| `--no-https` | Don't serve HTTPS on port 7443. |

On Linux, building needs `libasound2-dev` and `libudev-dev`. macOS needs nothing extra.

### On a touchscreen or tablet

- **HTTPS:** Pult is always also on `https://<ip>:7443`. Browsers allow
  controllers plugged into the screen (chapter 10), wake lock and "Add to
  Home Screen" only there; `localhost` counts as secure too. The certificate
  is Pult's own, so the browser warns once: choose Advanced > Proceed, or
  open `https://<ip>:7443/pult.crt` and trust it on that device to never see
  the warning. `scripts/make-cert.sh <ip>` with mkcert makes one signed by a
  local CA instead (`--tls-cert certs/pult.pem --tls-key certs/pult-key.pem`).
- **Pult app (Mac):** `desktop/make-mac-app.sh` builds `~/Applications/Pult.app`,
  Pult as its own app (no browser around it). It starts with a card listing
  the engines (pultd) announcing themselves on the network, and **This Mac**:
  the engine built into the app. The last used is selected. Tap one, then
  **Start**: the card shows the steps and closes once the windows are ready.
  If the engine doesn't answer, the card says so and keeps trying; pick
  another, or **Enter address…** when the network hides it (other subnet,
  VPN, no multicast).
  Every window is one screen: **File > New Window** (Cmd+N) opens the next
  free screen number, and windows come back on their display, in full screen,
  at the next start. Controllers work without the browser's prompts, the
  display does not sleep, and every key except the app's own menu keys goes
  to Pult. **View > Hide Mouse Pointer** for the touchscreen window,
  **View > Move to Next Display** (Cmd+Shift+D), **Pult > Connect…** (Cmd+,)
  for another pultd. Quitting asks first; the show keeps running on pultd.
  The UI comes from pultd, so a new Pult UI needs no new app (except for the
  engine on this Mac, which serves the UI built into the app). A crashed
  window loads again by itself.
- **The engine on this Mac (Pult Engine):** **This Mac** + **Start** opens
  Pult Engine, a small app of its own inside Pult.app, which runs the engine.
  Its window shows the show, DMX output, connected screens and the address
  other screens (an iPad) use. Pult crashing or quitting doesn't touch it:
  the lights keep going, and Pult connects again when reopened. Closing its
  window keeps the engine running (the Dock icon brings it back); the engine
  stops only with **Stop Engine** or quitting Pult Engine, after a question,
  or when quitting Pult and choosing **Stop Engine** there. Stopping saves the
  show first. A crashed engine starts again by itself (up to 3 times a
  minute). Shows, fixture library and certificate are in
  `~/Library/Application Support/Pult/engine` (**Show Files**), with the log
  in `engine.log`.
- **Touchscreens on a Mac:** macOS has no touchscreen driver; the Pult app
  has one built in: **Touchscreens** on the start card, or **Pult >
  Touchscreens** in the menu bar. It reads standard USB
  touchscreens (10 fingers), the iiyama ProLite T2234 and the Magedok T101F
  (one finger: its controller never leaves mouse mode). **Pair
  Touchscreens…** shows "Touch this screen" on each display in turn, so each
  touchscreen knows its display; the pairs are remembered. Allow Pult under
  Privacy & Security > Accessibility and Input Monitoring; when one is
  missing, the start card says which and opens it. On a Pult window
  every finger is a real touch (several faders at once); elsewhere one finger
  works as the mouse and two fingers scroll.
- **Touchscreen PC (Linux, Windows):** `scripts/kiosk.sh https://<ip>:7443` or
  `scripts\kiosk.ps1` opens Pult full screen in Chrome kiosk mode, with pinch
  zoom and swipe-back turned off. Leave with Alt+F4.
- Tap the **engine** dot in the header for the engine's address, how fast it
  answers, touch support and wake lock.

## The standard show

With no saved show, Pult starts a demo show: ten Showtec Sunstrip Active
(10-channel mode, each lamp a cell) on universe 1, a few groups, dimmer
presets, phasers and four sequences on executors 1-4. It is there to play
with. Start your own with **New Show** (below).

## Output: Art-Net and sACN

**Menu > DMX** sets where DMX goes, and what Pult takes in:

- The top shows whether Pult is sending, frame rate, packets and errors, and
  warns when a patched universe goes to no node. **Turn off** stops all DMX (see
  [Turn the output off](#turn-the-output-off)).
- **Send from**: which network card to use (leave it on Automatic unless the
  machine has several). **Art-Net** and **sACN** switch a whole protocol.
- **Visible to Art-Net tools** answers ArtPoll; off by default. Leave it off
  when Capture or another Art-Net program runs on the same computer; it then
  receives on 6454 and Pult sends to `127.0.0.1`.
- The list holds the **nodes**: the devices that turn Art-Net or sACN into DMX.
  **On/Off** in front switches a node at once.
- **Add a node** asks for its protocol and IP address (Art-Net also takes a
  broadcast address; sACN left empty is multicast). A **label**
  (Stage left) is optional and shows under the address. Then **Add a universe** for
  each Pult universe it should get, and set where it goes in the node: net,
  subnet and universe, or the sACN universe and priority (0-200). **Save**
  sends it. Tap a node in the list to change it or **Remove** it.
- **In, from another desk**: **Art-Net in** and **sACN in** (with the universes
  to listen to) let another desk play Pult's executors; map its channels in
  *Menu > Surfaces*. Off by default.
- **Oops** undoes every change here except Turn off.

Tip: many Art-Net nodes call their first output "Universe 1" but listen on port
address 0. If a node shows nothing, try port address 0.

The frame rate in the header opens this page; tap the show name for Backup and
the engine dot for the engine's address and speed.

## Shows, saving and autosave

**Menu > Backup** is the MA3 Backup menu:

- The top shows the loaded show, its version and whether it has unsaved
  changes. The keys below it act on that show or open their own step.
- **Save** writes a new version of the show (`shows/<name>/<name>.v0007.json`).
  Versions are never overwritten.
- **Save as** asks for a name and saves the show under it, starting at v0001.
  You go on in the new show: playback, the programmer and Oops carry on. The
  old show stays as it was last saved. A name that is taken can't be used.
- **Load** lists the saved shows with the time of their last save. Tap one to
  select it, then **Load** loads its latest version. The arrow in front of a
  show opens its older versions; they load the same way. Loading resets
  playback and the programmer. With unsaved changes Load turns into **Load
  without saving**: tap it again to go on.
- **New show** opens the New Show pop-up: a name, and what to keep. As on MA3,
  show data (patch, groups, presets, cues) is cleared by default; you can keep
  the patch, views, local settings, controller mappings and DMX protocol
  settings.
- **Download** saves the loaded show with its unsaved changes as a file on the
  device the browser runs on. In the Load step, **Download** does the same for
  the selected show or version, and **Upload** sends a show file to Pult as a
  new version without loading it. MA3's Save/Load to USB.
- **Import parts** asks for a show (or **From a file**) and opens
  **Partial show read** (MA3 Show Creator > Partial Show Read): tap groups,
  presets, sequences, MAtricks, shapes or appearances of the other show to
  pick them. What a pick uses comes along (purple); tap one to leave it
  behind, and its cues use your object in the same slot. `=` marks an object
  that is already the same in your show; it is never copied twice. A free
  slot keeps the object's number; for a taken one pick **Next free**,
  **Overwrite** or **Merge**. Fixtures match by Fixture ID: values of
  fixtures your show lacks are left out. **Read** in the title bar reads
  them; one **Oops** undoes it all (MA3 can't undo a PSR). The **Fixtures**
  tab reads fixtures too: their type comes along if your show lacks it, a
  taken Fixture ID moves to the next free one (what the other show stored for
  it follows), and a DMX address that is taken here lands unpatched. Views,
  macros and layouts are not read.

**Oops** (the key in Keys, or typed `Oops`) undoes the last show change. Views,
layouts and window settings are left as they are.

**Autosave:** every change is written to `shows/autosave.json` within a second.
After a crash or restart Pult comes back exactly where it was, including what
was playing, unless you start with `--fresh` or a saved version is newer than
the autosave.

> **Differs from MA3:** MA3 saves the show file over itself; Pult keeps every
> saved version. There is no rename or delete of shows in the UI yet.

## Screens and devices

Each browser has a **screen number** (Menu > Configure display, or
`?screen=2` in the URL). Two browsers with the same number show the same
screen and mirror each other. One device (a computer or iPad) can open several
screens, and decides itself which.

**Menu > Devices** lists every device that has opened Pult, also when it is
off. Tap one to give it a **name** and set **what it may do**: **Full**
(everything), **Program** (programmer, Store and editing; no Patch, output or
show loading) or **Playback only** (executors, faders, Go and views; nothing
stored). This counts for every screen it opens. New devices start with Full,
and the computer the engine runs on always has it. **Forget this device** takes
one that is off out of the list.

The engine remembers devices, not the show, so they stay the same in every
show. A device is one browser (or the Pult app): another browser on the same
computer, or cleared browser data, counts as a new device.

> **Differs from MA3:** MA3 has users and user profiles. Pult has devices
> with rights instead; views and screen layouts live in the show.

## Turn the output off

When another console on the same network runs the lights, turn Pult's output
off: **Menu > DMX > Turn off**, or `Output Off` from the
command line or a macro. Pult then sends no Art-Net and no sACN at all.

Output never comes back by itself. Every screen shows **Output is off**:

- **Turn output on** sends the current look at once (`Output On` does too).
- **Keep off** lets you work without output. The header shows **OUTPUT OFF**;
  tap it to get the choice back.

The switch belongs to the machine pultd runs on, not to the show, and output
stays on or off through a pultd restart.

> **Differs from MA3:** MA3 has Enable Output per DMX protocol. Pult has one
> switch for both.

## Lock the screens and controllers

Tap the **padlock** in the header (or **Menu > Lock**, or press **F9** or
**Pause** on a keyboard) to open the Lock pop-up. Pick one:

- **Screens + controls**: nothing works until you unlock.
- **Screens**: touches and keys do nothing; controllers keep playing.
- **Controls**: controllers do nothing; the screens work. The header shows
  **CONTROLS LOCKED**; tap it to unlock.

A lock is on every screen at once and survives a reload (it is not saved in
the show). Locked screens stay visible, dimmed. To unlock, **slide** the knob
to the end of the rail, or press F9. Faders without motors that moved while
locked pick up again instead of jumping.

**Password:** in the Lock pop-up, while nothing is locked, **Set password**
(Change, Remove). Then unlocking asks for it after the slide (F9 goes straight
to the field), and the CONTROLS LOCKED pop-up asks for it too. pultd checks it;
five wrong tries mean a 30 s wait. It is kept on this pultd in `station.json`
in the shows folder, not in the show. Forgot it? Restart pultd: it always
starts unlocked. Then remove it in the Lock pop-up.

> **Differs from MA3:** MA3's desk lock always locks everything and shows a
> plain lock page; you unlock by tapping the four corners. Pult can lock
> screens or controllers alone, the locked screen stays see-through, you
> slide to unlock, and a password is optional.
