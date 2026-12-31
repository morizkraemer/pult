// The one connection to pultd. Holds the latest show and state snapshot as
// reactive values; everything on screen reads from here.

import { keepParts } from './keepParts';
import type { Command, Show, Snapshot } from './types';

type Pending = { resolve: (v: unknown) => void; reject: (e: Error) => void };

class Engine {
  connected = $state(false);
  // Raw, not deep state: both are replaced whole by every message (25 Hz for
  // the snapshot) and never changed in place, so a deep proxy only costs.
  show = $state.raw<Show | null>(null);
  snap = $state.raw<Snapshot | null>(null);
  /** Browser seconds when the last snapshot arrived (for engineNow). */
  snapAt = 0;
  /** Engine seconds now, from the last snapshot's time (null before one). */
  engineNow(): number | null {
    const t = this.snap?.time;
    return typeof t === 'number' ? t + (performance.now() / 1000 - this.snapAt) : null;
  }
  /** Values the operator works with: the blind frame in Blind or Preview, else the stage. */
  get seen() { return this.snap?.blind_fixtures ?? this.snap?.fixtures ?? null; }
  version = $state('');
  /** Controller keys and encoders from the engine (lib/controller). */
  onInput: ((msg: any) => void) | null = null;
  /** DJ decks feed (lib/decks), only while this screen watches it. */
  onDecks: ((msg: any) => void) | null = null;
  /** Feedback for controllers this browser reads (lib/webControllers). */
  onControllerOut: ((msg: any) => void) | null = null;
  /** pultd asks this screen to offer its controllers again: the screen
   *  that read one let it go, and this one may take it over. */
  onDevicesAgain: (() => void) | null = null;
  /** A pop-up another screen sent to a screen (lib/popupRoute). */
  onPopup: ((msg: any) => void) | null = null;

  private ws: WebSocket | null = null;
  private nextId = 1;
  private pending = new Map<number, Pending>();
  private retry = 500;
  private url = '';
  private timer: ReturnType<typeof setTimeout> | null = null;
  /** Browser ms of the last message from pultd (snapshots come 25 times a second). */
  private heard = 0;
  /** The UI build pultd served this page with (from the first hello). */
  private ui: string | null = null;
  /** pultd serves a newer UI build than this page runs: reload at a quiet moment. */
  newUi = $state(false);
  /** Called after every (re)connect, e.g. to tell the engine our screen. */
  onOpen: (() => void)[] = [];

  connect(url = socketUrl('/ws')) {
    this.url = url;
    if (this.timer) clearTimeout(this.timer);
    this.timer = null;
    this.heard = performance.now();
    const ws = new WebSocket(url);
    this.ws = ws;
    // pultd can vanish without a goodbye (Wi-Fi drop, laptop asleep, server
    // gone): the socket then stays "open" for minutes. Snapshots arrive 25
    // times a second, so silence means the connection is dead.
    ws.onopen = () => {
      if (this.ws !== ws) return;
      this.heard = performance.now();
      this.connected = true;
      this.retry = 500;
      for (const f of this.onOpen) f();
    };
    ws.onclose = () => { if (this.ws === ws) this.lost(); };
    ws.onmessage = (ev) => {
      if (this.ws !== ws) return;
      this.heard = performance.now();
      this.receive(JSON.parse(ev.data));
    };
  }

  /** The connection is gone: fail what waits for a reply, try again. */
  private lost() {
    const ws = this.ws;
    this.ws = null;
    if (ws) {
      ws.onopen = ws.onclose = ws.onmessage = null;
      if (ws.readyState === WebSocket.OPEN || ws.readyState === WebSocket.CONNECTING) ws.close();
    }
    this.connected = false;
    for (const p of this.pending.values()) p.reject(new Error('connection lost'));
    this.pending.clear();
    // The engine keeps running without us; just keep trying.
    this.timer = setTimeout(() => this.connect(this.url), this.retry);
    this.retry = Math.min(this.retry * 2, 3000);
  }

  /** Once a second: drop a silent connection; retry at once when the
   *  network or the screen comes back instead of waiting out the backoff. */
  watch() {
    if (typeof window === 'undefined') return;
    setInterval(() => {
      if (this.ws?.readyState === WebSocket.OPEN && performance.now() - this.heard > SILENT_MS) this.lost();
      // A connect that hangs (host asleep) never fires close by itself.
      if (this.ws?.readyState === WebSocket.CONNECTING && performance.now() - this.heard > CONNECT_MS) this.lost();
    }, 1000);
    const now = () => {
      if (this.connected || !this.timer) return;
      this.retry = 500;
      this.connect(this.url);
    };
    window.addEventListener('online', now);
    document.addEventListener('visibilitychange', () => { if (!document.hidden) now(); });
  }

  /** A UI build id from pultd (hello or `ui` message). */
  private build(ui: string | null | undefined) {
    if (!ui) return;
    if (this.ui === null) this.ui = ui;
    else if (ui !== this.ui) this.newUi = true;
  }

  private receive(msg: any) {
    switch (msg.type) {
      case 'hello':
        this.version = msg.version;
        this.build(msg.ui);
        this.show = msg.show;
        break;
      case 'show':
        this.show = msg.show;
        break;
      case 'ui':
        this.build(msg.ui);
        break;
      case 'state':
        this.snapAt = performance.now() / 1000;
        this.snap = this.keepUnchanged(msg);
        // pultd holds back newer snapshots until this screen has kept up
        // (no reply; must match SEEN in pultd's api.rs).
        this.ws?.send('{"cmd":"seen"}');
        break;
      case 'input':
        this.onInput?.(msg);
        break;
      case 'decks':
        this.onDecks?.(msg);
        break;
      case 'midi_out':
      case 'hid_out':
        this.onControllerOut?.(msg);
        break;
      case 'devices_again':
        this.onDevicesAgain?.();
        break;
      case 'popup':
        this.onPopup?.(msg);
        break;
      case 'reply': {
        const p = this.pending.get(msg.id);
        if (!p) return;
        this.pending.delete(msg.id);
        if (msg.ok) p.resolve(msg.data);
        else p.reject(new Error(msg.error));
        break;
      }
    }
  }

  // The programmer and the selection rarely change between snapshots, but
  // arrive as new objects every time. Keeping the previous object when the
  // content is the same lets everything derived from them (encoder bar,
  // touched attributes) skip the work.
  private lastProg = '';
  private lastSel = '';
  private keepUnchanged(msg: Snapshot): Snapshot {
    const prev = this.snap;
    const prog = JSON.stringify(msg.state?.programmer);
    if (prev && prog === this.lastProg) msg.state.programmer = prev.state.programmer;
    // While a value moves, its selection and lines don't: what hangs on
    // those alone (preset pools) has nothing to work out again.
    else if (prev && msg.state?.programmer) keepParts(prev.state.programmer, msg.state.programmer);
    this.lastProg = prog;
    const sel = JSON.stringify(msg.selection);
    if (prev && sel === this.lastSel) msg.selection = prev.selection;
    this.lastSel = sel;
    return msg;
  }

  /** Sends one command; resolves with its data or rejects with the engine's error. */
  /** Browser ms of this screen's last command that can change the show (not pings or queries). */
  lastChange = 0;
  send(cmd: Command): Promise<any> {
    if (!this.ws || this.ws.readyState !== WebSocket.OPEN) {
      return Promise.reject(new Error('not connected to the engine'));
    }
    const c = (cmd as { cmd: string }).cmd;
    if (c !== 'ping' && !c.startsWith('get_') && !c.startsWith('list_')) this.lastChange = performance.now();
    const id = this.nextId++;
    // `id` is the request id, but edits such as delete_group or rename carry
    // their own `id` field at the same level. Send them nested in a batch so
    // the request id never replaces the object's id.
    const nested = cmd.cmd === 'edit' && 'id' in cmd;
    const { cmd: _, ...edit } = cmd;
    this.ws.send(JSON.stringify(nested ? { cmd: 'edit_batch', edits: [edit], id } : { ...cmd, id }));
    if (nested) {
      return new Promise((resolve, reject) => this.pending.set(id, { resolve: (r) => resolve((r as unknown[])?.[0] ?? null), reject }));
    }
    return new Promise((resolve, reject) => this.pending.set(id, { resolve, reject }));
  }

  /** Sends without a request id: the engine does not reply (controller
   *  input this browser forwards). */
  post(cmd: Command) {
    if (this.ws?.readyState === WebSocket.OPEN) this.ws.send(JSON.stringify(cmd));
  }

  /** Fire and forget, for high-rate input such as faders and encoders. */
  fire(cmd: Command) {
    this.send(cmd).catch((e) => console.warn(cmd.cmd, e.message));
  }
}

/** No message for this long on an open connection = dead (snapshots come every 40 ms). */
const SILENT_MS = 4000;
/** A connection attempt that has not opened after this long is given up. */
const CONNECT_MS = 5000;

/** Address of one of pultd's web sockets. */
export function socketUrl(path: string) {
  const proto = location.protocol === 'https:' ? 'wss' : 'ws';
  return `${proto}://${location.host}${path}`;
}

export const engine = new Engine();
