// Pult as its own app. It starts with a splash card listing the engines
// (pultd) announcing themselves on the network; nothing connects until one is
// clicked. Every window is one Pult screen (?screen=N) of that engine. Windows, their places and full screen come back
// on the next start. The UI is loaded live from pultd, so a UI change needs
// no new app. On a Mac the touch driver (scripts/touch-mac.swift, built into
// the app) runs inside it and hands fingers straight to the Pult window.
// "This Mac" on the splash card starts the engine built into the app, in
// Pult Engine, an app of its own (engine.js), so the lights outlive Pult.
const { app, BrowserWindow, Menu, dialog, ipcMain, powerSaveBlocker, screen, session, shell } = require('electron');
const { spawn } = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { engine } = require('./engine');
const { applyScale, readScale } = require('./scale');

app.setName('Pult');
const mac = process.platform === 'darwin';
const configFile = path.join(app.getPath('userData'), 'pult.json');

/** { server, touch, askQuit, windows: [{ screen, bounds, fullScreen, hidePointer }], touchPairs: { key: { id, label } } } */
const config = (() => {
  const d = { server: '', touch: true, askQuit: true, windows: [], touchPairs: {} };
  try { return { ...d, ...JSON.parse(fs.readFileSync(configFile, 'utf8')) }; } catch { return d; }
})();
let quitting = false;
/** Set once the windows are opened: before that the saved list stays as it is. */
let windowsLive = false;

const pultWindows = () => BrowserWindow.getAllWindows().filter((w) => !w.isDestroyed() && w.pultScreen);
const state = (w) => ({ screen: w.pultScreen, bounds: w.pultBounds, fullScreen: w.isFullScreen(), hidePointer: !!w.pultHidePointer });

function save() {
  if (!quitting && windowsLive) config.windows = pultWindows().map(state);
  fs.mkdirSync(path.dirname(configFile), { recursive: true });
  fs.writeFileSync(configFile, JSON.stringify(config, null, 2));
}

// pultd over plain http on the LAN is not a secure context; Web MIDI, WebHID
// and wake lock need one. Read at start, so a new address restarts the app.
const origin = (() => { try { return new URL(config.server).origin; } catch { return null; } })();
if (origin?.startsWith('http:')) app.commandLine.appendSwitch('unsafely-treat-insecure-origin-as-secure', origin);

// ---- Pult windows ----

function pultUrl(n) {
  const u = new URL(config.server);
  u.searchParams.set('screen', String(n));
  return u.toString();
}

/** Bounds on a connected display, else the middle of the main one. */
function onScreen(b) {
  if (b && screen.getAllDisplays().some(({ workArea: a }) =>
    b.x < a.x + a.width - 50 && b.x + b.width > a.x + 50 && b.y >= a.y - 10 && b.y < a.y + a.height - 50)) return b;
  const a = screen.getPrimaryDisplay().workArea;
  const width = Math.min(1280, a.width), height = Math.min(800, a.height);
  return { x: a.x + Math.round((a.width - width) / 2), y: a.y + Math.round((a.height - height) / 2), width, height };
}

const title = (n) => `Pult · Screen ${n}`;
/** True from clicking an engine until its windows have loaded (they stay hidden). */
let starting = false;

function openWindow(n, saved = {}, hidden = false) {
  const b = onScreen(saved.bounds);
  const w = new BrowserWindow({ ...b, show: !hidden, minWidth: 400, minHeight: 300, backgroundColor: '#000000', title: title(n), webPreferences: { preload: path.join(__dirname, 'pult-preload.js') } });
  w.pultFull = !!saved.fullScreen;
  w.pultScreen = n;
  w.pultBounds = b;
  w.pultHidePointer = !!saved.hidePointer;
  const wc = w.webContents;
  wc.setVisualZoomLevelLimits(1, 1).catch(() => {});  // no pinch zoom
  wc.setWindowOpenHandler(({ url }) => { if (/^https?:/.test(url)) shell.openExternal(url); return { action: 'deny' }; });
  wc.on('will-navigate', (e, url) => {
    if (new URL(url).origin === origin) return;
    e.preventDefault();
    if (/^https?:/.test(url)) shell.openExternal(url);
  });
  w.on('page-title-updated', (e) => e.preventDefault());
  // Pult changes the screen number inside the page too (Menu > Screen).
  wc.on('did-navigate-in-page', (_e, url) => {
    const s = parseInt(new URL(url).searchParams.get('screen') ?? '');
    if (s >= 1 && s !== w.pultScreen) { w.pultScreen = s; w.setTitle(title(s)); save(); menu(); }
  });
  // The page crashed: load it again; the engine and the show don't notice.
  wc.on('render-process-gone', (_e, d) => {
    if (d.reason === 'clean-exit' || w.isDestroyed()) return;
    console.warn(`screen ${w.pultScreen}: page ${d.reason}, reloading`);
    setTimeout(() => { if (!w.isDestroyed()) wc.loadURL(pultUrl(w.pultScreen)); }, 1000);
  });
  // A failed load also "finishes" (with Chromium's error page): not loaded.
  wc.on('did-start-loading', () => { w.pultFailed = false; });
  wc.on('did-fail-load', (_e, code, desc, _url, main) => { if (main && code !== -3) { w.pultFailed = true; offline(w, desc); } });
  wc.on('did-finish-load', () => { pointer(w); rescale(w); if (!w.pultFailed && !wc.getURL().startsWith('data:')) { w.pultLoaded = true; started(); } });
  const keep = () => { if (!w.isFullScreen() && !w.isMinimized()) w.pultBounds = w.getBounds(); save(); touch.rects(); };
  w.on('resize', () => rescale(w));
  w.on('moved', () => rescale(w));  // another display can have another density
  w.on('moved', keep);
  w.on('resized', keep);
  for (const e of ['enter-full-screen', 'leave-full-screen']) w.on(e, keep);
  for (const e of ['show', 'hide', 'minimize', 'restore']) w.on(e, () => touch.rects());
  w.on('close', (e) => {
    if (quitting) return;
    // Off a Mac, closing the last window quits; it comes back on the next start.
    const last = !mac && pultWindows().length === 1;
    if (!ask(last ? 'Quit Pult?' : `Close ${title(w.pultScreen)}?`, last ? 'Quit' : 'Close')) return e.preventDefault();
    if (last) { save(); quitting = true; }
    w.pultClosed = true;
  });
  // Only a window someone closed leaves the list (not one closed by quitting).
  w.on('closed', () => { if (w.pultClosed && !quitting) save(); touch.rects(); menu(); });
  w.on('focus', menu);
  if (!hidden && saved.fullScreen) w.once('ready-to-show', () => w.setFullScreen(true));
  touch.attach(w);
  wc.loadURL(pultUrl(n));
  menu();
  return w;
}

/** Draws the window at its screen's Scale; the page says which (pult-preload.js). */
const rescale = (w) => applyScale(w, w.isDestroyed() ? 1 : screen.getDisplayMatching(w.getBounds()).scaleFactor);
ipcMain.on('pult:scale', (e, n) => {
  const w = pultWindows().find((w) => w.webContents === e.sender), s = readScale(n);
  if (!w || s === null || new URL(e.senderFrame?.url ?? 'about:blank').origin !== origin) return;
  w.pultScale = s;
  rescale(w);
});

/** The lowest screen number no window shows. */
function freeScreen() {
  const used = new Set(pultWindows().map((w) => w.pultScreen));
  let n = 1;
  while (used.has(n)) n++;
  return n;
}

function newWindow() {
  if (!config.server || starting || !pultWindows().length) return showSplash();
  // A little down from the window in front, else on the display with the mouse.
  const f = BrowserWindow.getFocusedWindow();
  const a = screen.getDisplayNearestPoint(screen.getCursorScreenPoint()).workArea;
  const b = f?.pultBounds ? { ...f.pultBounds, x: f.pultBounds.x + 30, y: f.pultBounds.y + 30 }
    : { x: a.x + 60, y: a.y + 40, width: Math.min(1280, a.width - 120), height: Math.min(800, a.height - 80) };
  openWindow(freeScreen(), { bounds: b }).focus();
  save();
}

/** Hides the mouse pointer over this window (for the touchscreen). */
async function pointer(w) {
  const wc = w.webContents;
  if (w.pultPointerCss) { await wc.removeInsertedCSS(w.pultPointerCss).catch(() => {}); w.pultPointerCss = null; }
  if (w.pultHidePointer) w.pultPointerCss = await wc.insertCSS('*, *::before, *::after { cursor: none !important; }').catch(() => null);
}

const esc = (s) => String(s).replace(/[<>&"']/g, (c) => `&#${c.charCodeAt(0)};`);
function offline(w, why) {
  // While starting, the splash card says so and offers the others.
  if (starting) {
    splashState.mode = 'pick';
    splashState.problem = `${engineLabel()} isn't answering`;
    sendSplash();
    setTimeout(() => { if (starting && !w.isDestroyed()) w.webContents.loadURL(pultUrl(w.pultScreen)); }, 3000);
    return;
  }
  const html = `<body style="background:#000;color:#ccc;font:15px -apple-system,system-ui,sans-serif;display:grid;place-content:center;height:100vh;margin:0;text-align:center;cursor:default">
    <div><div style="font-size:22px;color:#fff;margin-bottom:8px">Can't reach the engine</div>
    <div>${esc(config.server)}<br>${esc(why)}</div>
    <div style="margin-top:14px;color:#888">Trying again every 3 seconds. Pult &gt; Connect… picks another one.</div></div></body>`;
  w.webContents.loadURL('data:text/html;charset=utf-8,' + encodeURIComponent(html));
  setTimeout(() => { if (!w.isDestroyed() && w.webContents.getURL().startsWith('data:')) w.webContents.loadURL(pultUrl(w.pultScreen)); }, 3000);
}

/** Asks before quitting or closing (Pult > Ask Before Quit or Close turns it off). */
function ask(message, yes) {
  if (!config.askQuit) return true;
  return dialog.showMessageBoxSync({
    type: 'question', message, buttons: [yes, 'Cancel'], defaultId: 0, cancelId: 1,
    detail: 'The show keeps running on the engine.',
  }) === 0;
}

// ---- Splash card: start-up steps, and the engines on the network ----

let splash = null;
let stopBrowsing = null;
const found = new Map();
/** { mode: 'pick' | 'start', problem, engine: null | 'starting' | 'running' (This Mac's, started by Start) } */
const splashState = { mode: 'pick', problem: null, engine: null };

/** The engine picked, as the list names it ("BHF on pult-server"), else its address. */
function engineLabel() {
  const p = [...found.values()].find((f) => f.url === config.server);
  if (p?.show) return `${p.show} on ${p.name}`;
  if (p) return p.name;
  try { return new URL(config.server).host; } catch { return 'The engine'; }
}

function showSplash(mode = 'pick') {
  splashState.mode = mode;
  if (mode === 'pick') splashState.problem = null;
  if (splash) { sendSplash(); return splash.focus(); }
  const a = screen.getPrimaryDisplay().workArea;
  splash = new BrowserWindow({
    width: 520, height: 400, x: a.x + Math.round((a.width - 520) / 2), y: a.y + Math.round((a.height - 400) / 2),
    frame: false, resizable: false, minimizable: false, maximizable: false, fullscreenable: false,
    title: 'Pult', backgroundColor: '#121212', show: false,
    webPreferences: { preload: path.join(__dirname, 'splash-preload.js') },
  });
  splash.loadFile(path.join(__dirname, 'splash.html'));
  splash.once('ready-to-show', () => splash?.show());
  splash.webContents.on('did-finish-load', sendSplash);
  splash.on('closed', () => {
    splash = null;
    stopBrowsing?.(); stopBrowsing = null; found.clear();
    // Closed with nothing on screen: nothing left to do.
    if (starting || !pultWindows().some((w) => w.isVisible())) quit();
  });
  // pultd announces itself as _pult._tcp (crates/pultd/src/announce.rs).
  const { Bonjour } = require('bonjour-service');
  const bonjour = new Bonjour();
  const b = bonjour.find({ type: 'pult' });
  stopBrowsing = () => { b.stop(); bonjour.destroy(); };
  b.on('up', (s) => {
    const ips = (s.addresses ?? []).filter((a) => /^\d+\.\d+\.\d+\.\d+$/.test(a)), ip = ips.find((a) => near(a)) ?? ips[0];
    if (!ip) return;
    found.set(s.fqdn, { name: s.name, show: s.txt?.show ?? '', url: `http://${ip}:${s.port}/` });
    sendSplash();
  });
  b.on('down', (s) => { found.delete(s.fqdn); sendSplash(); });
  findLocal();
}
// "This Mac": the engine on this Mac when one runs (one listening only on
// loopback doesn't announce itself), else the one built into the app, which
// Start starts. Looked at again while the card is open.
async function findLocal() {
  while (splash) {
    const s = await engine.status();
    if (!splash) return;
    if (s || engine.available()) found.set('local', { name: 'This Mac', show: s?.show ?? '', url: engine.url, local: true, running: !!s });
    else found.delete('local');
    sendSplash();
    await new Promise((r) => setTimeout(r, 2000));
  }
}
/** Whether this machine has an address in the same network as `ip`. */
function near(ip, own = Object.values(os.networkInterfaces()).flat()) {
  const n = (a) => a.split('.').reduce((v, b) => v * 256 + Number(b), 0) >>> 0;
  return own.some((i) => i.family === 'IPv4' && ((n(i.address) ^ n(ip)) & n(i.netmask)) === 0);
}
function sendSplash() {
  if (!splash) return;
  // The engine on this Mac is the "This Mac" row, not also its announcement.
  const mine = new Set(Object.values(os.networkInterfaces()).flat().map((i) => i.address));
  const hasLocal = found.has('local');
  // An engine with a second network port (for the DMX node) announces itself
  // there too, as "name (2)", at an address this machine may not reach.
  const list = [...found.values()].filter((p) => p.local
    || (near(new URL(p.url).hostname) && (!hasLocal || p.url === config.server || !mine.has(new URL(p.url).hostname))));
  // The last used one is always listed, also when it doesn't announce itself.
  if (config.server && !list.some((p) => p.url === config.server)) {
    const local = [...found.values()].find((p) => p.local && p.url === config.server);
    try { list.push(local ?? { name: new URL(config.server).host, show: '', url: config.server, bare: true }); } catch {}
  }
  const ws = pultWindows(), loaded = ws.filter((w) => w.pultLoaded).length;
  const steps = [];
  if (splashState.engine) steps.push(splashState.engine === 'starting'
    ? { state: 'now', text: 'Starting the engine on this Mac…' } : { state: 'ok', text: 'Engine on this Mac running' });
  if (touch.available()) steps.push(touch.blocked ? { state: 'bad', text: 'Touchscreens: macOS permission missing' } : touch.screens.length
    ? { state: 'ok', text: `Touchscreens: ${touch.screens.map((t) => t.name).join(', ')}` }
    : { state: touch.proc ? 'ok' : 'wait', text: touch.proc ? 'Touch driver on' : 'Touch driver off' });
  steps.push(loaded ? { state: 'ok', text: `Connected to ${engineLabel()}` } : { state: 'now', text: `Connecting to ${engineLabel()}…` });
  steps.push({ state: loaded === ws.length && ws.length ? 'ok' : loaded ? 'now' : 'wait', text: `Opening ${ws.length === 1 ? '1 window' : `${ws.length} windows`}…` });
  splash.webContents.send('pult:splash', {
    ...splashState, steps, touch: touch.available() ? {
      on: config.touch, blocked: touch.blocked, ready: !!touch.proc && !touch.blocked,
      screens: touch.screens.map((t) => ({ name: t.name, display: displayName(t.display) })),
    } : null, current: config.server, foot: `Pult app ${app.getVersion()}`,
    found: list.sort((a, b) => (b.local ?? false) - (a.local ?? false) || a.name.localeCompare(b.name)),
  });
  // The list needs more room than the steps.
  const h = splashState.mode === 'pick' ? (touch.available() ? 500 : 470) : 340;
  if (splash.getBounds().height !== h) { const b = splash.getBounds(); splash.setBounds({ ...b, y: b.y + Math.round((b.height - h) / 2), height: h }); }
}

/** Opens the saved windows hidden; they show, and the card closes, once all have loaded.
 * "This Mac" first starts the engine built into the app, when none runs. */
async function startConnect() {
  starting = true;
  windowsLive = true;
  showSplash('start');
  if (config.server === engine.url && engine.available() && !(await engine.status())) {
    splashState.engine = 'starting';
    sendSplash();
    try {
      await engine.start();
    } catch (err) {
      starting = false;
      splashState.engine = null;
      splashState.mode = 'pick';
      splashState.problem = `The engine on this Mac didn't start (${err.message})`;
      return sendSplash();
    }
    splashState.engine = 'running';
  }
  for (const s of config.windows.length ? config.windows : [{ screen: 1 }]) openWindow(s.screen, s, true);
  save();
  sendSplash();
}
function started() {
  if (!starting) return;
  sendSplash();
  const ws = pultWindows();
  if (!ws.every((w) => w.pultLoaded)) return;
  starting = false;
  for (const w of ws) { w.show(); if (w.pultFull) w.setFullScreen(true); }
  setTimeout(() => splash?.close(), 400);
}

ipcMain.on('pult:splash-close', (e) => { if (splash && e.sender === splash.webContents) splash.close(); });
ipcMain.on('pult:connect', (e, url) => {
  if (!splash || e.sender !== splash.webContents) return;
  if (splashState.engine === 'starting') return;
  let u;
  try { u = new URL(/^\w+:\/\//.test(url) ? url : 'http://' + url); } catch { return; }
  if (!/^https?:$/.test(u.protocol)) return;
  if (!u.port && u.protocol === 'http:') u.port = '7400';
  config.server = u.origin + '/';
  save();
  // The secure-origin switch is read at start: another engine restarts the
  // app, which then connects without asking again.
  if (u.origin !== origin) { app.relaunch({ args: [...process.argv.slice(1).filter((a) => a !== '--connect'), '--connect'] }); return quit(); }
  if (starting) { splashState.mode = 'start'; splashState.problem = null; sendSplash(); for (const w of pultWindows()) w.webContents.loadURL(pultUrl(w.pultScreen)); return; }
  if (pultWindows().length) return splash.close();  // already on it
  startConnect();
});

// The card's Touchscreens page.
ipcMain.on('pult:touch', (e, what) => {
  if (!splash || e.sender !== splash.webContents || !touch.available()) return;
  if (what === 'on' || what === 'off') touch.turn(what === 'on');
  if (what === 'pair') pairTouchscreens();
  // Only these two pages of System Settings.
  const page = { accessibility: 'Privacy_Accessibility', input: 'Privacy_ListenEvent' }[what];
  if (page) shell.openExternal(`x-apple.systempreferences:com.apple.preference.security?${page}`);
});

// ---- Controllers: MIDI, HID, wake lock, full screen allowed for pultd ----

function permissions() {
  const s = session.defaultSession;
  const ours = (url) => { try { return new URL(url).origin === origin; } catch { return false; } };
  s.setPermissionRequestHandler((wc, _perm, cb) => cb(ours(wc.getURL())));
  s.setPermissionCheckHandler((_wc, _perm, requesting) => ours(requesting));
  s.setDevicePermissionHandler((d) => ours(d.origin));
  // Pult asks only for controllers it knows; Electron has no chooser, so take
  // the first. Once allowed, the others come back through getDevices.
  s.on('select-hid-device', (e, details, cb) => { e.preventDefault(); cb(details.deviceList[0]?.deviceId ?? ''); });
  // pultd's self-made certificate on https://<ip>:7443.
  app.on('certificate-error', (e, _wc, url, _err, _cert, cb) => { if (ours(url)) { e.preventDefault(); cb(true); } else cb(false); });
}

// ---- Touch driver (Mac) ----

const displayName = (id) => screen.getAllDisplays().find((d) => d.id === id)?.label || 'no display';

const touch = {
  proc: null,
  /** The macOS permission the driver waits for: 'accessibility' or 'input' (Input Monitoring). */
  blocked: null,
  get binary() { return path.join(process.resourcesPath, 'touch-mac'); },
  available() { return mac && fs.existsSync(this.binary); },
  start() {
    if (this.proc || !config.touch || !this.available()) return;
    const p = spawn(this.binary, ['--pult'], { stdio: ['pipe', 'pipe', 'inherit'] });
    this.proc = p;
    let rest = '';
    p.stdout.on('data', (d) => {
      const lines = (rest + d).split('\n');
      rest = lines.pop();
      for (const l of lines) {
        if (!l.startsWith('@')) { if (l) console.log('touch:', l); continue; }
        try { this.event(JSON.parse(l.slice(1))); } catch (e) { console.warn('touch:', e.message); }
      }
    });
    p.on('exit', () => {
      if (this.proc === p) {
        this.proc = null;
        // Without Input Monitoring the driver stops: look again until it is allowed.
        if (this.blocked === 'input') setTimeout(() => this.start(), 5000);
      }
      menu(); sendSplash();
    });
    p.stdin.on('error', () => {});
    for (const w of pultWindows()) this.attach(w);
    this.rects();
    this.pairs();
  },
  stop() { const p = this.proc; this.proc = null; this.screens = []; this.blocked = null; p?.kill(); },
  /** The driver switch, in the menu and on the splash card. */
  turn(on) { config.touch = on; save(); if (on) this.start(); else this.stop(); menu(); sendSplash(); },
  /** Tells the driver where the Pult pages are: "x y w h;…" in global points. */
  rects() {
    if (!this.proc) return;
    const r = pultWindows().filter((w) => w.isVisible() && !w.isMinimized())
      .map((w) => { const b = w.getContentBounds(); return [b.x, b.y, b.width, b.height].join(' '); });
    this.proc.stdin.write('pages ' + r.join(';') + '\n');
  },
  /** The touchscreen -> display pairs, with today's display ids. */
  pairs() {
    if (!this.proc) return;
    const all = screen.getAllDisplays();
    const r = Object.entries(config.touchPairs).map(([key, p]) => {
      const d = all.find((d) => d.id === p.id && d.label === p.label) ?? all.find((d) => d.label === p.label) ?? all.find((d) => d.id === p.id);
      return d ? `${key}=${d.id}` : null;
    }).filter(Boolean);
    this.proc.stdin.write('pairs ' + r.join(';') + '\n');
  },
  /** Touchscreens the driver has: [{ key, name, display }]. */
  screens: [],
  onPairTouch: null,
  /** Fingers go in through the DevTools protocol as real touches. */
  attach(w) {
    if (!this.proc || w.pultTouch) return;
    const dbg = w.webContents.debugger;
    try { dbg.attach('1.3'); } catch { return; }
    w.pultTouch = true;
    const on = () => dbg.sendCommand('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 10 }).catch(() => {});
    on();
    w.webContents.on('did-finish-load', on);
  },
  target: null,
  /** { type, first, fingers: [[id, x, y]] } in global points; or a list of touchscreens, a pairing touch, or the permission missing. */
  event({ type, first, fingers, screens, key, by }) {
    if (type === 'screens') { this.screens = screens; this.blocked = null; sendSplash(); return menu(); }
    if (type === 'blocked') { this.screens = []; this.blocked = by; sendSplash(); return menu(); }
    if (type === 'pairTouch') return this.onPairTouch?.(key);
    if (first) {
      const [, x, y] = fingers[0] ?? [];
      this.target = pultWindows().find((w) => {
        const b = w.getContentBounds();
        return w.pultTouch && x >= b.x && x < b.x + b.width && y >= b.y && y < b.y + b.height;
      }) ?? null;
      this.target?.focus();
    }
    const w = this.target;
    if (!w || w.isDestroyed()) return;
    const b = w.getContentBounds(), k = w.webContents.getZoomFactor();
    const touchPoints = fingers.map(([id, x, y]) => ({ id, x: (x - b.x) / k, y: (y - b.y) / k }));
    w.webContents.debugger.sendCommand('Input.dispatchTouchEvent', { type, touchPoints }).catch(() => {});
    if ((type === 'touchEnd' && !fingers.length) || type === 'touchCancel') this.target = null;
  },
};

/** Shows "Touch this screen" on each display in turn; the touchscreen touched
 *  is paired with it. Skip for a display without touch, Esc stops. */
async function pairTouchscreens() {
  if (!touch.proc || touch.onPairTouch) return;
  touch.proc.stdin.write('pairing 1\n');
  try {
    for (const d of screen.getAllDisplays()) {
      const r = await new Promise((done) => {
        const o = new BrowserWindow({ ...d.bounds, frame: false, alwaysOnTop: true, backgroundColor: '#000000', skipTaskbar: true, focusable: true });
        o.setAlwaysOnTop(true, 'screen-saver');
        let result = 'skip';
        o.on('page-title-updated', (_e, t) => { if (t === 'skip' || t === 'stop') { result = t; o.close(); } });
        o.on('closed', () => { touch.onPairTouch = null; done(result); });
        touch.onPairTouch = (key) => { result = key; if (!o.isDestroyed()) o.close(); };
        const html = `<body style="background:#000;color:#fff;font:20px -apple-system,system-ui,sans-serif;display:grid;place-content:center;height:100vh;margin:0;text-align:center">
          <div><div style="font-size:40px;font-weight:600;color:#e8c21c">Touch this screen</div>
          <div style="color:#999;margin:10px 0 28px">${esc(d.label || 'Display')} · ${d.size.width}×${d.size.height}</div>
          <button id="s" style="font:inherit;font-size:16px;padding:12px 22px;background:#222;color:#fff;border:1px solid #555;border-radius:4px">Not a touchscreen</button>
          <div style="color:#666;font-size:14px;margin-top:16px">Esc stops pairing</div></div>
          <script>document.getElementById('s').onclick=()=>document.title='skip';addEventListener('keydown',(e)=>{if(e.key==='Escape')document.title='stop'})</script></body>`;
        o.loadURL('data:text/html;charset=utf-8,' + encodeURIComponent(html));
        o.focus();
      });
      if (r === 'stop') break;
      if (r === 'skip') continue;
      // One touchscreen per display, one display per touchscreen.
      for (const [k, p] of Object.entries(config.touchPairs)) if (k === r || p.id === d.id) delete config.touchPairs[k];
      config.touchPairs[r] = { id: d.id, label: d.label };
    }
  } finally {
    touch.proc?.stdin.write('pairing 0\n');
    save();
    touch.pairs();
    menu();
  }
}

// ---- Menu: only these keys stay with the app, every other key goes to Pult ----

function menu() {
  const f = BrowserWindow.getFocusedWindow();
  const pult = f?.pultScreen ? f : null;
  const open = pultWindows().sort((a, b) => a.pultScreen - b.pultScreen);
  const connectItem = { label: 'Connect…', accelerator: 'CmdOrCtrl+,', click: () => showSplash() };
  const askItem = { label: 'Ask Before Quit or Close', type: 'checkbox', checked: config.askQuit, click: (i) => { config.askQuit = i.checked; save(); } };
  Menu.setApplicationMenu(Menu.buildFromTemplate([
    ...(mac ? [{ label: 'Pult', submenu: [
      { role: 'about' }, { type: 'separator' }, connectItem,
      ...(engine.helper() ? [{ label: 'Open Pult Engine', click: () => engine.show() }] : []),
      ...(touch.available() ? [{ label: 'Touchscreens', submenu: [
        { label: 'Touchscreen Driver', type: 'checkbox', checked: config.touch, click: (i) => touch.turn(i.checked) },
        { type: 'separator' },
        ...(touch.screens.length ? touch.screens.map((t) => ({
          label: `${t.name} → ${displayName(t.display)}`, enabled: false,
        })) : [{ label: touch.blocked ? 'macOS permission missing' : touch.proc ? 'No touchscreen connected' : 'Driver off', enabled: false }]),
        { type: 'separator' },
        { label: 'Pair Touchscreens…', enabled: !!touch.proc && touch.screens.length > 0, click: pairTouchscreens },
      ] }] : []),
      askItem,
      { type: 'separator' }, { role: 'hide' }, { role: 'hideOthers' }, { type: 'separator' }, { role: 'quit' },
    ] }] : []),
    { label: 'File', submenu: [
      { label: 'New Window', accelerator: 'CmdOrCtrl+N', click: newWindow },
      { label: 'Close Window', accelerator: 'CmdOrCtrl+W', role: 'close' },
      ...(mac ? [] : [{ type: 'separator' }, connectItem, askItem, { type: 'separator' }, { role: 'quit' }]),
    ] },
    // Copy and paste in Pult's text fields need these on a Mac.
    { label: 'Edit', submenu: [{ role: 'cut' }, { role: 'copy' }, { role: 'paste' }, { role: 'selectAll' }] },
    { label: 'View', submenu: [
      { label: 'Reload', accelerator: 'CmdOrCtrl+Shift+R', enabled: !!pult, click: () => session.defaultSession.clearCache().finally(() => pult.webContents.loadURL(pultUrl(pult.pultScreen))) },
      { label: 'Hide Mouse Pointer', type: 'checkbox', enabled: !!pult, checked: !!pult?.pultHidePointer, click: (i) => {
        pult.pultHidePointer = i.checked; pointer(pult); save();
      } },
      { type: 'separator' },
      { role: 'togglefullscreen' },
      { label: 'Move to Next Display', accelerator: 'CmdOrCtrl+Shift+D', enabled: !!pult && screen.getAllDisplays().length > 1, click: () => nextDisplay(pult) },
      { type: 'separator' },
      { role: 'toggleDevTools' },
    ] },
    { label: 'Window', submenu: [
      { role: 'minimize' }, { role: 'zoom' }, ...(mac ? [{ role: 'front' }] : []), { type: 'separator' },
      ...open.map((w) => ({ label: title(w.pultScreen), type: 'checkbox', checked: w === f, click: () => w.focus() })),
    ] },
  ]));
}

/** Same size and place on the next display; full screen stays full screen. */
function nextDisplay(w) {
  const all = screen.getAllDisplays();
  const here = screen.getDisplayMatching(w.pultBounds);
  const to = all[(all.findIndex((d) => d.id === here.id) + 1) % all.length].workArea, from = here.workArea;
  const b = w.pultBounds;
  const width = Math.min(b.width, to.width), height = Math.min(b.height, to.height);
  const nb = {
    x: to.x + Math.max(0, Math.min(b.x - from.x, to.width - width)),
    y: to.y + Math.max(0, Math.min(b.y - from.y, to.height - height)), width, height,
  };
  const full = w.isFullScreen();
  const move = () => { w.setBounds(nb); w.pultBounds = nb; if (full) setTimeout(() => w.setFullScreen(true), 100); save(); };
  if (full) { w.once('leave-full-screen', () => setTimeout(move, 100)); w.setFullScreen(false); } else move();
}

// ---- App ----

function quit() { quitting = true; save(); app.quit(); }
app.on('before-quit', (e) => {
  if (quitting) return;
  // The engine on this Mac keeps running in Pult Engine unless asked to stop.
  if (config.askQuit && engine.appRunning()) {
    const r = dialog.showMessageBoxSync({
      type: 'question', message: 'Stop the engine on this Mac too?',
      detail: 'Stopping it saves the show and DMX output stops. Kept running, the lights stay as they are; Pult Engine stops it later.',
      buttons: ['Keep Engine Running', 'Stop Engine', 'Cancel'], defaultId: 0, cancelId: 2,
    });
    if (r === 2) return e.preventDefault();
    if (r === 1) engine.stop();
  } else if (pultWindows().length && !ask('Quit Pult?', 'Quit')) return e.preventDefault();
  save();
  quitting = true;
});

if (!app.requestSingleInstanceLock()) app.quit();
else {
  // Opened again (Dock, Finder): show the windows; with none, make one.
  app.on('second-instance', () => {
    const ws = pultWindows();
    if (!ws.length || starting) return showSplash(splashState.mode);
    for (const w of ws) { if (w.isMinimized()) w.restore(); w.show(); }
    ws[0].focus();
  });
  app.whenReady().then(async () => {
    // The UI comes live from pultd. Older pultds sent no cache rules, so
    // Chromium kept an old index.html and showed an old UI: start clean.
    await session.defaultSession.clearCache().catch(() => {});
    permissions();
    powerSaveBlocker.start('prevent-display-sleep');
    for (const e of ['display-added', 'display-removed', 'display-metrics-changed']) screen.on(e, () => { touch.pairs(); touch.rects(); menu(); });
    touch.start();
    menu();
    // Always pick the engine first, unless the app just restarted for one.
    if (config.server && process.argv.includes('--connect')) startConnect();
    else showSplash();
  });
  app.on('activate', () => { if (!pultWindows().length && !splash) showSplash(); });
  // Closing the last window keeps the app running on a Mac, like other Mac apps.
  app.on('window-all-closed', () => { if (!mac) quit(); });
}
