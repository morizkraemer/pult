# Pult

A self-built lighting console: a headless Rust engine on a server, a web UI on
the FOH touchscreen, MIDI controllers as the physical surface. Only the engine
ever sends DMX; every UI is just a client of its WebSocket API, so the UI can
change freely without touching the engine.

The web UI lives in `ui/` (Svelte + TypeScript, built with Vite). `pultd` serves
the built UI at `/`; the bare debug page stays at `/debug`.

**Using Pult:** see the [user manual](docs/manual/README.md).

## Layout

| Crate | What it is |
|---|---|
| `crates/pult-core` | Show data model, runtime state, versioned show files, and the pure per-frame render. No network, no clock. |
| `crates/pult-artnet` | Art-Net 4 packet encoding: ArtDmx (with sequence byte) and ArtPollReply. |
| `crates/pult-sacn` | sACN (E1.31) data packet encoding. |
| `crates/pult-gdtf` | GDTF import into Pult fixture types. |
| `crates/pult-library` | Fixture library: Pult's own types (`fixtures/`), local store of used types, Open Fixture Library and GDTF Share downloads. |
| `crates/pultd` | The daemon: fixed-rate output loop, Art-Net sockets, WebSocket API, debug page. |
| `ui` | The console UI for the FOH touchscreen (or any browser). Only talks to the WebSocket API. |

## Run

After a pull, one command installs what changed, builds and starts it:

```sh
./dev.sh                 # then open http://localhost:7400
./dev.sh --hot           # plus Vite with hot reload on http://localhost:5173
./dev.sh -- --artnet-dest 192.168.178.127   # arguments after -- go to pultd
```

On Linux, building needs the ALSA headers for MIDI input
(`sudo apt-get install libasound2-dev`, or `alsa-lib-devel` on Fedora). macOS
and Windows need nothing extra.

By hand:

```sh
(cd ui && npm ci && npm run build)   # once, and after UI changes
cargo run -p pultd -- --artnet-dest 192.168.178.127
# UI:         http://<host>:7400/
# API:        ws://<host>:7400/ws
# debug page: http://<host>:7400/debug
```

For UI work, run `npm run dev` in `ui/` next to a running `pultd`; Vite
proxies `/ws` to `127.0.0.1:7400` and reloads on save.

Options (`pultd --help`): `--listen`, `--shows <dir>`, `--show <name>`,
`--show-version <n>`, `--fresh` (ignore the autosave), `--ui <dir>` (default `ui/dist`), `--artnet-dest <ip[:port]>` (overrides the show's
Art-Net routes), `--artnet-bind <ip>` (send from this interface, overrides the show), `--no-sacn`, `--fps` (default 44),
`--tls-cert <pem> --tls-key <pem>` (your own certificate for HTTPS; without them pultd makes a self-signed one in `certs/`), `--https-listen` (default `0.0.0.0:7443`), `--no-https`.

### On a touchscreen or tablet

- **Pult app (Mac)**: `desktop/make-mac-app.sh` builds `~/Applications/Pult.app`
  (Electron): finds pultd on the network (mDNS `_pult._tcp`) and on this Mac
  (127.0.0.1:7400), one window per
  screen restored on its display, controllers without prompts, built-in
  touch driver for the iiyama T2234 (`scripts/touch-mac.swift`). The UI is
  loaded from pultd, so UI changes need no new app. **This Mac** starts the
  engine built into the app in Pult Engine (`desktop/engine/PultEngine.swift`,
  own window and Dock icon, outlives Pult). `cd desktop && npm i && npm start`
  runs it from the repo (there This Mac starts the repo's built pultd).
- **FOH touchscreen**: `scripts/kiosk.sh [url]` (Linux, macOS) or
  `scripts\kiosk.ps1 [url]` (Windows) opens Pult in Chrome kiosk mode with its
  own profile: full screen, no pinch zoom, no swipe back, no crash bubbles.
  Leave with Alt+F4. The scripts list the OS settings worth changing on a
  show machine (sleep, edge swipes, touch keyboard).
- **HTTPS**: pultd always also serves `https://<ip>:7443` with a self-signed
  certificate it makes in `certs/` (for localhost, the machine's name and
  every address; remade when an address is new). On plain `http://<ip>` a
  browser withholds controllers (Web MIDI, WebHID), wake lock and app
  install. Accept the certificate warning once per screen, or trust
  `https://<ip>:7443/pult.crt` on the device to skip it for good. For a
  certificate signed by a local CA use `scripts/make-cert.sh <ip>` (mkcert)
  and `--tls-cert certs/pult.pem --tls-key certs/pult-key.pem`. On iPad, Add
  to Home Screen then gives a full-screen app.
- **Controllers at the screen**: the screen with controller input on reads
  MIDI and HID controllers plugged into its own computer (Chrome or Edge, over
  HTTPS) and forwards them to pultd, so pultd can run on a server.
- Setup → **This screen** shows touch points, secure context, wake lock and
  the round trip to the engine, and has a Fullscreen button.

With no saved show, `pultd` starts the **standard show** (`--show` defaults
to "Pult"): ten Showtec Sunstrip Active in 10 Channel mode (one dimmer per
lamp, each lamp a cell), fixtures 1-10 patched back to back on universe 1 at
1, 11, 21, … 91, so lamps are 1.1 … 10.10. The type is hand-written and
bundled in `crates/pult-core/fixtures/` (the MAC Viper AirFX type is still
there and in the local library). Groups: 1 All Sunstrips, 2 Odd, 3 Even,
4 Left, 5 Right, 6 All lamps, 7 Odd lamps, 8 Even lamps, 9 Outer lamps.
Dimmer presets 1.1 Full, 1.2 Half, 1.3 Glow, 1.4 Off; phasers Dimmer wave,
Lamp chase and Wings wave across all 100 lamps; sequences Main, Wave, Chase
and Blinder on executors 1-4 (9 group master, 10 grand master, 11 FX
speed). Tests use a separate small generic patch (`sample::sample_show`).

## Tests

```sh
cargo test
```

`crates/pult-core/tests/render.rs` is where "this show plus these moves gives
exactly these DMX values" lives.

## How a frame is made

Two OS threads run at 30 Hz (MA3's default DMX refresh rate; `--fps` up to 60). The render thread locks the engine, renders and
publishes a copy of the frame; the send thread only ever reads the latest
copy, so it never waits on the engine. A slow command or a stuck lock makes
the stage hold its last look; output never stops. Show safety:

- A command that panics is undone (show and runtime state as before it) and
  answered with an error; the engine lock is never left poisoned.
- If rendering panics, the last frame keeps going out; the engine restores
  the autosave, and if it fails again drops running cues and the programmer
  (keeping the show). `output.engine_error` and `output.stalled_s` in the
  state report it.
- Numbers are checked where commands enter: negative fades, delays, waits
  and step lengths, and out-of-range numbers, are refused with an error.
  Shows loaded from files get the same times clamped to 0 (`Show::sanitize`).

Each frame:

1. `state.tick()` advances Follow / Wait triggers.
2. `render(show, state, now)`, a pure function:
   1. running sequences and their cue lines, with fades and delays
   2. merge: HTP for Dimmer, LTP (latest triggered) for everything else
   3. phasers from running sequences, on top of their static values
   4. programmer on top (inactive values, then active, then its phasers), so the operator always wins
   5. group masters, grand master, blackout (intensity only)
   6. encode to 512-byte buffers (8/16-bit, virtual dimmer for fixtures without one)
3. Each routed universe goes out every frame, as ArtDmx and/or sACN. That is
   also the keep-alive backdrop needs.

Resolved cue values (what each cue holds, tracking included) are cached per
show revision, so a frame does not re-walk the cue list; tracking cues build
on the previous cue's cached values, and a Go reuses the frames' cache. Any
show edit clears it, so the first frame after an edit is a cold one. Measure
with `cargo run --release -p pult-core --example render_bench -- 1500 200`
(fixtures, tracking cues): about 1.4 ms/frame at 300 fixtures and 6 ms at
1,500 on a cloud VM (was 15 ms and 160 ms); a cold frame is ~50 ms at 1,500.

By default the daemon sends Art-Net from an ephemeral port and never holds
UDP 6454, so Capture, a visualiser or another console on the same machine
can receive on 6454 (send to `127.0.0.1`). With the show setting
`output.artpoll_reply` on, it also listens on 6454 (with SO_REUSEADDR /
SO_REUSEPORT), answers ArtPoll and sends from 6454. On one machine with
Capture, leave that off: macOS hands unicast packets on a shared port to
only one of the programs.

## Show model

Everything saved lives in one JSON document (`pult_core::Show`):

- **Fixture types** → modes → channels (attribute, coarse offset, optional fine
  offset, default, `cell`) and a `virtual_dimmer` flag.
- **Fixtures**: id, name, type + mode, optional patch (universe 1-based,
  address 1-512), optional stage position, `invert_pan` / `invert_tilt`
  (applied on output only).
- **Multi-instance fixtures (cells)**, MA3 style: a channel with `cell: n`
  belongs to cell `n` of its fixture, so fixture 301 has cells `301.1` …
  `301.10` (JSON: a fixture id is a number, a cell id the string `"301.3"`).
  Each cell is a fixture of its own for selection, groups, presets, cues,
  HTP, masters and phaser/fan spread. A value given to the fixture lands on
  the fixture if it has the attribute itself, else on every cell that has it
  (`Fixture 301 At 50` sets all ten lamps of a Sunstrip; a phaser on 301
  spreads across its cells). A group master on 301 also scales its cells.
  OFL matrix pixels and GDTF geometry references (or repeated geometries,
  like ten lamps each with a Dimmer) import as cells. Pult ships a Showtec
  Sunstrip Active type (10 Channel mode, one lamp dimmer per cell) in the
  local library.
- **Groups**: ordered fixture lists.
- **Presets**: values at three levels, global → per fixture type → per
  fixture (most specific wins). Global values make one "Red" work on any
  fixture with red. Each preset sits in an MA3 pool by kind (1 Dimmer,
  2 Position, 3 Gobo, 4 Color, 5 Beam, 6 Focus, 7 Control, 21 All) and is
  addressed as `pool.number` (`"4.11"`); `number` defaults to the id.
- **Phasers** (MA3-style): a list of steps (attribute values), absolute or
  relative, with BPM, phase from/to spread across the line's target in group
  order, width (intensity on-time per step) and transition (0 = chase, 1 =
  smooth wave), size (swing), wings (mirror the spread in N parts) and
  blocks (N neighbours share a phase). Each step has values, a `length`
  (share of the cycle), optional `width`/`transition` overrides and
  `curve_in`/`curve_out` (`sine` or `linear`); a bare value map still loads
  as a step. A cue line or the programmer runs a phaser on a group; it
  fades in and out with its cue. A speed master (50% = normal, 100% =
  double, 0 = stopped) scales the BPM; see Masters.
- **Sequences → cues → lines**. A line is `target` (group or fixtures) +
  `content` (values, preset, or phaser) + optional fade/delay. Stored values
  and recipes are the same structure and are resolved live every frame, so a
  fixture added to a group shows up in every cue using that group, and editing
  a preset updates every cue using it. Per sequence: tracking, wrap, off fade,
  auto start / auto stop (fader up from 0 starts, down to 0 stops, as in MA3).
- **Executors**: page, slot, assignment (sequence, group master, grand master,
  speed master 3.1-3.16, rate master), fader function and key functions (default
  Go, Flash, Off; also GoBack, Temp, Toggle, Swap, Top, Pause, Select, Solo =
  Go here and Off everywhere else, Learn = tap tempo on a speed master).
  Controllers can address executors by slot on the current page. Fader
  functions on a sequence:
  - Master: intensity of the sequence; auto start/stop.
  - Temp: on while up, and the master.
  - Crossfade (MA3 X-Fade): leaving either end runs a Go and the fader is the
    fade's progress (delays and line timings scale with it); reaching the
    other end completes it.
  - Rate: this sequence's fade speed (50% = normal, 100% = double).
  - Speed (MA3): this sequence's individual phaser speed (50% = normal);
    used when the sequence has no Speed Master.
- **Masters**: the rate master scales every cue fade, delay and wait (50% =
  normal; it multiplies with a sequence's own Rate fader). Changing a rate
  mid-fade continues from where the fade is. MA3 speed masters 3.1-3.16
  exist without executors; an executor gets one by assignment
  (`{"speed_master": n}`, command line `Assign Master 3.n At Executor x`).
  A master scales phaser speed (50% = normal); with a BPM (Learn taps,
  `speed_bpm`, `Master 3.n At BPM 120`) phasers it drives run at that BPM
  instead of their own. Which master a phaser follows (MA3): its own link
  (`Phaser.speed_master`), else its sequence's Speed Master setting, else
  the sequence's Speed fader; programmer phasers without a link run at their
  own speed. A sequence's Rate Master setting scales its cue times by that
  speed master (fader 50% / 60 BPM = normal). Show files from before 10 Dec
  convert on load: FX speed executors become 3.1, 3.2 … and sequences get
  Speed Master 3.1 (what Auto used).
- **Sequence playback options**: `priority` (lowest, low, normal, high,
  highest): a higher priority wins outright, intensity included; equal
  priorities merge HTP / latest Go. `mib` (move in black): once a cue has
  finished, fixtures dark in it and lit in the next cue already take the next
  cue's non-intensity values, so they don't move while fading up. Cue parts
  are lines with their own fade and delay; the release fade is `off_fade`.
- **UI settings**: free-form `ui` map for console settings (`set_ui`).
- **Output**: Art-Net routes (Pult universe → port address → destination IP)
  and sACN routes (Pult universe → sACN universe, multicast or unicast,
  priority). One universe can go out both ways at once, e.g. Art-Net to the
  current node and sACN to the Show VLAN. The sACN CID is derived from the
  machine id, so it stays the same across restarts. Settings:
  - `artnet_enabled`, `sacn_enabled` (default on), and `enabled` per route;
    switching sACN off sends the E1.31 stream-terminated packets so
    receivers let go at once.
  - `interface`: local IPv4 to send from (also the sACN multicast
    interface). If this machine does not have it, output uses the OS default
    and the state's `output.interface_error` says why; it retries every 5 s.
  - `sacn_source_name` (default "Pult", max 63 bytes).
  - `artpoll_reply` (default off): answer ArtPoll on UDP 6454, see above.
  - Command-line flags override these and show up in `output.overrides`.

Show files are versioned: `shows/<name>/<name>.v0001.json`, `.v0002.json`, …
Saving always creates a new file (create-new, never overwrite), and invalid
shows are refused.

Autosave: every second, if anything changed, `pultd` writes `shows/autosave.json`
with the current show (saved or not), the programmer, running cues, faders and
masters and the engine clock. It is replaced atomically (temp file, fsync,
rename), so a crash or power cut leaves the previous autosave, never a broken
one; versioned files are never touched. On start without `--show` it comes back
to the autosaved show, with unsaved changes still marked unsaved and cues
carrying on where they were (a fade that was running restarts from its previous
cue; Oops history is not kept). With `--show X` it does so only if the autosave
is of show X. It is skipped with `--fresh` or `--show-version`, and when a newer
version of that show was saved since.

## WebSocket API

Send JSON with a `cmd` and an optional `id`; the reply echoes the `id`:

```json
→ {"id": 7, "cmd": "executor_go", "executor": 1}
← {"type": "reply", "id": 7, "ok": true, "data": null}
← {"type": "reply", "id": 8, "ok": false, "error": "unknown sequence 42"}
```

The engine also pushes:

- `hello` on connect (with the show and `ui`, the id of the UI build pultd
  serves),
- `show` whenever the show changes (and again to a screen that fell behind
  and skipped messages),
- `ui` when the UI build in `--ui` changes: screens reload at a quiet moment,
- `state` 25 times a second: programmer, running playbacks with current
  and next cue, fader levels, grand master, blackout, resolved fixture values,
  DMX for every universe, and output status (interface in use and why the
  configured one is not, Art-Net source port, sACN CID, command-line
  overrides, fps, worst frame lateness, send
  errors).

Connections: pultd pings every screen every 3 s and drops one that sends
nothing for 10 s or takes over 5 s to take a message. A screen treats 4 s
without any message as a dead connection and reconnects. index.html is
served with `Cache-Control: no-cache`, the hashed files under /assets as
immutable, so a new UI build is never hidden by a browser cache.

| Command | Fields |
|---|---|
| `ping` | does nothing; for timing the round trip |
| `get_show` | |
| `put_show` | `show`: replaces the whole show (validated first) |
| `new_show` | `name`, `keep` (optional list of `show_data`, `patch`, `views`, `local_settings`, `controllers`, `dmx_protocols`): MA3 New Show; starts a show that keeps those parts of the current one and saves its v0001 at once. Refuses a name that is already a saved show. No Oops back to the old show |
| `edit` | one show edit, `op` + its fields (see below) |
| `edit_batch` | `edits: [...]`, applied as one transaction (all or nothing) |
| `oops` | undo the last show change (up to 100 steps) |
| `import_gdtf` | `file_base64`, `name?`: adds or replaces a fixture type from a .gdtf file (also kept in the local library) |
| `library_search` | `query`, `sources?` (`local`, `ofl`, `gdtf_share`; default all) → `{hits, errors, gdtf_share_configured}` |
| `library_import` | `source`, `key` (from a hit): downloads if needed, keeps it in the local library, puts the type into the show |
| `library_settings` | → `{gdtf_share: {user, password_set}, dir}` |
| `library_set_settings` | `gdtf_share_user?`, `gdtf_share_password?` |
| `save_show` | → `{version, path}` |
| `list_versions` | `name?` |
| `load_show` | `name?`, `version?` (latest if omitted) |
| `list_shows` | → `[{slug, name, latest, versions}]` |
| `list_interfaces` | → `[{name, ip, loopback}]`: this machine's IPv4 interfaces, for the output interface setting |
| `set_ui` | `key`, `value` (any JSON; `null` deletes): console/UI settings saved in the show under `ui`, not an Oops step |
| `select` | `fixtures: [id]`, `mode?` (`replace` default, `add`, `remove`, `toggle`) |
| `select_group` | `group`, `mode?`: a group stays a group in the selection, so presets on it become recipes |
| `select_next` / `select_prev` / `select_all` | MA3 Next / Prev: step through the selection one fixture at a time; `select_all` goes back to all |
| `set_attribute` | `attribute` (e.g. `"Dimmer"`, `"ColorR"`, `"Pan"`), `value` 0-1 |
| `nudge_attribute` | `attribute`, `delta` (encoder turn, e.g. `0.01`); starts from what the fixture outputs now |
| `apply_preset` | `preset`: id (`3`) or address (`"4.3"`); one recipe line per selected group, one for loose fixtures |
| `apply_phaser` | `phaser`: runs it on the selection, like a preset |
| `clear` | MA3 three-step: selection, then active values (they stay on stage as inactive and are no longer stored), then everything |
| `release` | `attributes?` (none = all): the selection's values leave the programmer and a Release line takes their place; stored, those attributes go back to default and stop tracking from that cue |
| `invert` | selects the fixtures of the selected groups (all fixtures when none) that are not selected now |
| `programmer_timing` | `delay?`, `from?`, `to?`: individual fade (or delay) for the active selection, fanned from `from` to `to` by MAtricks position (`Fade 0 Thru 3`); no `from` removes it |
| `track_sheet` | `sequence`: per cue `{number, name, own, blocked, tracked, source, released, own_release, assert, release, track_until, break}`: own/tracked values (fixture → attribute → value), `blocked` own values equal to what tracks in, `source` the cue number each tracked value comes from, `released` what the cue before had and this one no longer has, `own_release` what the cue's own Release lines release, plus the cue's tracking settings |
| `clear_selection` / `clear_active` / `clear_all` | one step directly |
| `update` | `sequence?`, `cue?`, `mode?`, `cue_only?`: writes active programmer values into the current cue of running sequences (or, with both, into that cue, running or not). `mode` `original` (default, MA3 Original Content Only): only values already there change, and a tracked value changes in the cue it is stored in; `add_new`: the whole programmer goes into the cue. `cue_only`: the cue after stays as it was → `{cues}` |
| `update_preset` | `preset`: changes values the preset already holds for those fixtures → `{values}` |
| `store_cue` | `sequence`, `number?`, `name?`, `fade?`, `mode?` (`create` default, `overwrite`, `merge`, `remove` = take the programmer's content out of the cue, `release` = store the programmer's attributes as Release), `cue_only?` (tracking sequences: the next cue keeps what it had), `shield?` (MA3 Tracking Shield: `off`, `up_from_zero` = the new values stop at the next cue where the fixture's dimmer comes up from 0, `above_zero` = at the next cue where it is above 0), `filter?` (store only these feature groups, e.g. `["color"]`); creates the sequence if needed. Cues with a Break after the stored cue keep what they showed |
| `store_group` | `group`, `name?`: stores the selection |
| `store_preset` | `preset` (id or `"pool.number"`), `name?`, `kind?` for new ids (`dimmer`, `position`, `gobo`, `color`, `beam`, `focus`, `control`, `all`), `scope?` (`selective` = per fixture, default; `global` = per fixture type; `universal` = every fixture), `mode?` on an existing preset (`merge` default, `overwrite`, `remove`, `create` = refuse) → `{preset, address}` |
| `load_cue` | `sequence`, `number`: MA3 Edit Cue, the cue's lines replace the programmer (selection kept; stored values become hand values) |
| `blind` | `on`: the programmer stays off stage; the state's `blind_fixtures` shows what it would look like |
| `preview` | `sequence`, `cue?` (number, default first): shows that cue in `blind_fixtures`, stage untouched; `sequence: null` turns it off |
| `highlight` | `on`: active selection (the stepped fixture while stepping) at full and open white on stage, never stored |
| `freeze` | `on`: output holds the last frame |
| `programmer_fade` | `seconds` (0-60, 0 = snap): programmer changes fade on stage over this long (MA3 programmer time) |
| `go` / `back` / `off` / `pause` | `sequence` (pause toggles; off fades over the sequence's off fade, a second off cuts) |
| `goto` | `sequence`, `cue` (index); like MA3 Goto it asserts (sends tracked values again). A Go only sends what the cue stores or changes: tracked values keep their LTP order, so they do not take fixtures back from a sequence triggered since |
| `flash` | `sequence`, `on` (press / release) |
| `executor_go` / `executor_back` / `executor_off` / `executor_pause` | `executor` **or** `slot` (+ `page?`, default current page) |
| `executor_flash` | same, plus `on` |
| `executor_key` | same, plus `key` (0-based) and `pressed`; does what the executor's key config says |
| `fader` | same, plus `value` 0-1 |
| `page` | `page` |
| `learn` | `master` (1-16), or `executor` / `slot` (+ `page?`) it is on: tap tempo → `{bpm}` |
| `speed_bpm` | same, plus `bpm` (`null` clears: phasers use their own BPM) |
| `speed_level` | `master` (1-16), `value` 0-1 (0.5 = normal): MA3 `Master 3.n At 50` |
| `grand_master` | `value` 0-1 |
| `blackout` | `on` |
| `get_state` | |
| `input` | `device`, `control`, `value`, `raw?`: a value from a controller the browser reads (gamepad); see Controllers |
| `input_learn` | `on`: report the next control that moves in state `input.learned` |
| `input_bind` | `binding` (`device`, `control`, `target`, `mode?`, `feedback?`, `name?`): adds it, replacing a binding on the same control; ends learn |
| `input_unbind` | `device`, `control` |
| `set_input` | `input`: the whole controller setup (`bindings`, `artnet_in`, `sacn_in`, `sacn_in_universes`) |

The engine also pushes `{"type": "input", "target": "key", "key": "Please", "pressed": true}`
and `{"type": "input", "target": "encoder", "index": 1, "delta": 0.01}` for
controls bound to command keys and encoders; the screen with controller
input on (Input mapping, "This screen") acts on them.

## Controllers

Menu → Input mapping (v4 board "Input mapping"). Any MIDI device, DMX
input or gamepad: pick a console target (executor fader or key on the
current page or a fixed page, encoder 1-6, a command key, grand master,
blackout, page ±), then move the hardware (learn). Bindings are stored in
the show (`show.input`) and point at console controls, never at show
objects, so a controller can be swapped and the show still works.

- **MIDI** (`pultd`, midir): ports are looked for every 2 s, so devices can be
  plugged in while Pult runs. Notes, CCs and pitch bend. Feedback goes out on
  the MIDI output port with the same name.
- **Profiles** (optional, `pult-core/src/input.rs`): Behringer X-Touch in MC
  mode (motor faders on pitch bend, button LEDs) and Akai APC mini mk2 (pad
  colours, track/scene LEDs) add control names and feedback. Without a
  profile there is no feedback and faders pick up: they act once they pass
  the console level, so a page change or a touch on screen never makes a
  level jump.
- **Encoders**: an absolute knob turns by its change; endless encoders in
  three relative encodings (learn guesses which); gamepad sticks set a speed.
- **DMX input**: Art-Net (UDP 6454, shared with other software; Art-Net
  universes Pult itself sends are ignored) and sACN (listed universes). For
  another desk such as a dot2 driving Pult's executors through dummy
  channels; no feedback. Off by default.
- **Gamepad**: the browser reads it (Gamepad API) and forwards it, only on
  the screen with controller input on (default: screen 1).

### Show edits

Sent as `{"cmd": "edit", "op": "<op>", ...}` or inside `edit_batch`. Edits
that carry their own `id` (`delete_group`, `rename` …) must go inside
`edit_batch`: on a flat `edit` the request `id` and the object `id` are the
same JSON field, so the request id would win. Every
edit is validated against the whole show before it is kept, so an
overlapping patch or a dangling reference is refused and nothing changes.
Deleting something still in use is refused with the list of users unless
`"force": true`, which also removes the references.

| Op | Fields |
|---|---|
| `rename_show` | `name` |
| `set_output` | `output`: the whole output config (see Show model); validated, Oops-able |
| `put_fixture_type` / `delete_fixture_type` | `fixture_type` / `id` |
| `add_fixtures` | `fixture_type`, `mode`, `first_id`, `count?`, `name`, `universe?`, `address?` (patched back to back) |
| `put_fixture` | `fixture` |
| `patch` | `fixture`, `patch` (`{universe, address}` or `null`) |
| `delete_fixtures` | `ids` (also removes them from groups, presets and cues) |
| `renumber_fixture` | `from`, `to`: changes a fixture id in groups, presets, cues and the programmer; refuses ids in use |
| `renumber_fixtures` | `map: [[from, to], ...]`, applied together (swaps and shifting a block work) |
| `put_group` / `delete_group` | `group` / `id`, `force?` |
| `put_preset` / `delete_preset` | `preset` / `id`, `force?` |
| `put_phaser` / `delete_phaser` | `phaser` / `id`, `force?` |
| `rename` | `pool` (`group`, `preset`, `phaser`, `sequence`), `id`, `name` |
| `put_sequence` / `delete_sequence` | `sequence` / `id`, `force?` |
| `update_sequence` | `id`, any of `name`, `tracking`, `wrap`, `off_fade`, `auto_start`, `auto_stop`, `priority`, `mib`, `off_when_overridden` (the sequence goes off once other sequences have taken everything it controls) |
| `put_cue` | `sequence`, `cue` (inserted in number order, replaces the same number) |
| `update_cue` | `sequence`, `number`, any of `name`, `fade`, `delay`, `trigger`, `note`, `assert` (`none`, `assert` = a Go sends tracked values again with the timing of the cue that stored them, `x_assert` = with this cue's timing), `release` (true: nothing tracks into the cue), `track_until` (MA3 Tracking Distance: last cue number this cue's values track to, `null` = until changed), `break` (feature groups that stores into earlier cues can no longer change here, `[]` = all, `null` = no break) |
| `copy_cue` | `sequence`, `number`, `to`, `to_sequence?` |
| `block_cue` | `sequence`, `number`: the cue restates every value it tracks in (tracking sequences), so edits to earlier cues no longer reach it |
| `unblock_cue` | `sequence`, `number`: drops the cue's hand values that only repeat what tracks in |
| `track_edit` | `sequence`, `cues` (numbers), `fixtures`, `attributes`, `value` (0-1, or `"release"`, `"remove"` = the cue's own value goes, `"block"` = restate what tracks in), `cue_only?` (the cue after the last edited one keeps what it showed): MA3 track sheet editing → `{changed}` |
| `put_cue_line` | `sequence`, `number`, `index?` (replace that line; none = add at the end), `line` |
| `delete_cue_line` | `sequence`, `number`, `index` |
| `move_cue_line` | `sequence`, `number`, `from`, `to` (later lines win) |
| `renumber_cue` | `sequence`, `number`, `to` |
| `delete_cue` | `sequence`, `number` |
| `assign` | `page`, `slot`, `assignment`, `fader?`, `keys?` |
| `executor_keys` | `page`, `slot`, `keys`: e.g. `["go", "flash", "off"]` (default). Functions: `go`, `go_back`, `flash`, `temp`, `toggle`, `swap`, `top`, `pause`, `off`, `select`, `empty` |
| `clear_slot` | `page`, `slot` |
| `fix_executor` | `page`, `slot`, `on?` (MA3 Fix: shown at its slot on every page; no `on` toggles) |
| `label_page` | `page`, `name` (MA3 Store/Label Page; names are unique) |
| `delete_page` | `page` (its executors and name; running sequences keep running) |
| `copy_page` / `move_page` | `from`, `to` (onto a page without executors) |

## UI

MA3 concepts, any hardware: the touchscreen alone is a full console, and
controllers will bind to console controls (executors, encoders, keys) rather
than to a fixed device.

- **Screens, windows and views** as on MA3. Each browser window is a screen
  with a number (Menu → Configure display, or `?screen=2` in the address);
  devices on the same number mirror each other. A screen is a dotted grid
  (20 × 11 by default, cells stretch with the window). Tap an empty cell to
  add a window (or drag to draw one), drag a title bar to move, drag the
  corner to resize, double tap a title to fill the free space, ≡ opens the
  window's settings (title bar, font size, pool columns, preset pool,
  Delete window). Windows never overlap.
- **View pool and view bar**: a view is one screen's windows with their
  settings. View buttons N.1 … N.10 on the right recall a view on this
  screen; hold one (or Store, then tap) to store; an empty one clears the
  screen. Command line: `View 3`, `Store View 5 "Busk"`, `Delete View 5`,
  `Label View 2 "Cues"`, `Assign View 2 At ViewButton 1.4`. A new show starts
  with View 1 Program, View 2 Playback and View 3 Phaser.
- **Phasers** are made in the programmer, as on MA3: select fixtures, tap the
  encoder bar's **Phaser** layer (runs the current phaser on the selection if
  none is running). The layer shows a step bar (◀ ▶ phaser, All, 1/N…, + and −
  step) and seven encoders: the selected step's value of the shown attribute
  (or all steps), Speed, Phase, Width, Transition, Size, Wings. In this layer
  the fixture sheet adds purple Phaser, Phase and step-value columns, and
  attributes run by the phaser turn purple.
- **Phasers follow MAtricks**: with MAtricks (Blocks, Groups, Wings,
  Shuffle, axis) or a selection grid set, `Phaser N` takes its phase
  spread from them and keeps it in the line (`spread`); with neither, the
  phaser's own Blocks and Wings apply.
- **Fade and Delay layers** on the encoder bar give each selected fixture
  its own fade or delay (programmer `timing`): the first encoder moves all
  (Align shapes it), the second fans it across the selection (first 0,
  last most), Reset removes it. Phasers applied in the programmer ripple in
  by it, and Store writes it into the cue lines (`timing`), so cues fade
  and phasers come in fixture by fixture on playback too.
- **On stop** (phaser setting): Fade out (default; the cue's fade on a cue
  change, else Stop fade), Snap off, or Finish cycle (each fixture runs to
  the end of its cycle). Applies to cue changes, sequence Off and clearing
  the programmer.
- **Phaser editor** is a normal window (View 3 puts it next to the fixture
  sheet, sequence sheet, phaser pool and groups) and adapts to its size: from
  about 12×8 the full editor (curve, preview, step list with curve in/out,
  every setting, optional pool column); around 9×6 curve, preview and step
  list, with the settings on the encoder bar; at 6×4 curve and preview.
  It edits the same phaser and step as the encoder bar. `Edit Phaser 2`
  picks phaser 2 and turns on the Phaser layer. Edits are live; a run of
  changes to one phaser is one Oops step.
- **Menu** (under the view bar), MA3 order: Backup (save, Oops, shows, versions), Patch, Output configuration (interface, Art-Net and sACN routes, ArtPoll), Input mapping, Network (engine, connected screens and rights, this screen) and Configure display (screen
  number, grid size, bars: view bar, command line, encoder bar, playback
  bar; Lock windows). Views and screens are saved in the show (`set_ui`
  keys `views` and `screen.N`).
- **Patch** follows the v4 mockup board (selected fixture shows Pan/Tilt invert and its cells; types list their cell count): fixture types on the left (pick one, then Add fixtures or Change type; Import from library or a .gdtf file), the patch table with its function row (Add fixtures, Repatch, Unpatch, Change type, Delete, Discard, Apply), the universe map and the selected fixture on the right. Tap a fixture value (FID, Name, Patch, Type, Mode) to edit it; with several fixtures FID and Patch count up back to back. Changes are staged: overlaps show red and block Apply, Apply sends one all-or-nothing edit that Oops undoes. Tapping a free channel in the map patches the selection there.
- **Command line** at the bottom, MA3 syntax: `Fixture 1 Thru 4 + 7 At 50`,
  `Group 2 + Group 5 At Preset 4.3`, `Phaser 2`, `Edit Phaser 2`, `Store Cue 5 /merge "Chorus"`,
  `Store Preset 4.12 "Lime"`, `Update`, `Update Preset 4.3`, `Store Executor 4`,
  `Assign Sequence 2 At Executor 1.3`, `Label Group 1 "Front"`,
  `Delete Preset 4.7`, `Go Executor 1`, `Goto Cue 3`, `Page 2`, `Oops`,
  cells `Fixture 301.3`, `301.1 Thru 301.5` (or `301.1 Thru 5`), and
  `Fixture 301 Patch 1.15` (`Patch -` unpatches), which stages the change in
  the Patch draft: Apply it in Patch.
  Fixtures and groups add to the selection (groups stay groups, so presets
  on them become recipes); `-` takes them out. A bare number is a fixture.
  Executors are `slot` on the current page or `page.slot`. Keys, pool tiles
  and executor labels type into it; with a verb such as Store typed, tapping
  a tile completes and runs the command.
- **Programmer**: Prev / Next / All step through the selection; Clear is
  MA3's three steps (selection, active values become inactive, everything).
- **Colours**: yellow = selected, red = active programmer values, muted red =
  inactive values, green = running.
- **Encoder bar**: feature groups (Dimmer, Position, Gobo, Color, Beam,
  Focus, Control); encoders for the selection's attributes send relative
  turns. Drag or scroll. The preset pool shown follows the feature group.
- **Playback bar** along the bottom of every screen, so the show can always be
  grabbed; the Playbacks window has full executors whose keys follow each
  executor's key config, faders, the grand master, the sequence sheet and
  settings (keys, fader function) of the selected executor.

- **Touch**: faders and encoders follow one finger each, so several move at
  once; they send at most once per frame. Command, Go and Flash keys act on
  press. Pinch and double-tap zoom, page scroll, pull-to-refresh, swipe back
  and long-press menus are blocked (`app.css`, `lib/device.svelte.ts`). On a
  touchscreen the command line does not open the OS keyboard (the command
  keys type); the ABC key opens it for names. Title-bar chips grow on touch
  screens (`--bar-h`, `--chip-h`). The screen is kept awake (wake lock) where
  the browser allows it.

The parser and planner (`ui/src/lib/commandline.ts`) are pure and tested
(`npm test`).

## Fixture library

Fixture types are fetched on demand (Patch → Add fixtures → *Import fixture
type…*) and copied into the show, so a saved show never needs the internet.
Every type you use is also kept in the local library folder (`--library`,
default `library/`, git-ignored, with the original .gdtf / OFL file), so
patching works offline later. Sources:

- **Pult library** (`fixtures/` in this repo): our own GDTF files for
  fixtures with no good type anywhere else, built into the engine, tagged
  *Pult* in the search. Each has a manifest entry in `fixtures/library.json`
  (revision, manual it is based on, author, what is tested on real
  hardware). How to add one: `fixtures/README.md`.
- **Open Fixture Library** (open-fixture-library.org, MIT): no account. The
  index comes from its GitHub repository (refreshed weekly) and fixtures are
  converted from OFL's JSON (OFL does not export GDTF).
- **GDTF Share** (gdtf-share.com): needs your own free account, entered in
  the library's *GDTF Share login* (stored in `library/settings.json` on that
  machine only). Following its API terms the list is refreshed every two
  hours and not used when older than 24 hours, uploads are labelled
  Manufacturer or User, and Pult credits "Powered by GDTF".
- A **.gdtf file** imported by hand.

Live download tests: `cargo test -p pult-library -- --ignored`.

## Not built yet

Crossfade fader function, the real venue patch, scribble strips on
controller displays,
and the real UI. GDTF import reads modes, channels (8/16-bit) and defaults;
multi-break fixtures and wheels are not used yet; a multi-instance fixture's
cells get numbers, not names, and the fixture sheet always lists every cell.
