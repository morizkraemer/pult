// Pult as its own app. Every window is one Pult screen (?screen=N) of the
// pultd picked in the Connect window, which lists the pultds announcing
// themselves on the network. Windows, their places and full screen come back
// on the next start. The UI is loaded live from pultd, so a UI change needs
// no new app. On a Mac the touch driver (scripts/touch-mac.swift, built into
// the app) runs inside it and hands fingers straight to the Pult window.
const { app, BrowserWindow, Menu, dialog, ipcMain, powerSaveBlocker, screen, session, shell } = require('electron');
const { spawn } = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');

app.setName('Pult');
const mac = process.platform === 'darwin';
const configFile = path.join(app.getPath('userData'), 'pult.json');

/** { server, touch, askQuit, windows: [{ screen, bounds, fullScreen, hidePointer }], touchPairs: { key: { id, label } } } */
const config = (() => {
  const d = { server: '', touch: true, askQuit: true, windows: [], touchPairs: {} };
  try { return { ...d, ...JSON.parse(fs.readFileSync(configFile, 'utf8')) }; } catch { return d; }
})();
let quitting = false;

const pultWindows = () => BrowserWindow.getAllWindows().filter((w) => !w.isDestroyed() && w.pultScreen);
const state = (w) => ({ screen: w.pultScreen, bounds: w.pultBounds, fullScreen: w.isFullScreen(), hidePointer: !!w.pultHidePointer });

function save() {
  if (!quitting) config.windows = pultWindows().map(state);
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
let firstLoad = true;

function openWindow(n, saved = {}) {
  const b = onScreen(saved.bounds);
  const w = new BrowserWindow({ ...b, minWidth: 400, minHeight: 300, backgroundColor: '#000000', title: title(n) });
  w.pultScreen = n;
  w.pultBounds = b;
  w.pultHidePointer = !!saved.hidePointer;
  const wc = w.webContents;
  wc.setVisualZoomLevelLimits(1, 1);  // no pinch zoom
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
  wc.on('did-fail-load', (_e, code, desc, _url, main) => { if (main && code !== -3) offline(w, desc); });
  wc.on('did-finish-load', () => { if (!wc.getURL().startsWith('data:')) firstLoad = false; pointer(w); });
  const keep = () => { if (!w.isFullScreen() && !w.isMinimized()) w.pultBounds = w.getBounds(); save(); touch.rects(); };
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
  if (saved.fullScreen) w.once('ready-to-show', () => w.setFullScreen(true));
  touch.attach(w);
  wc.loadURL(pultUrl(n));
  menu();
  return w;
}

/** The lowest screen number no window shows. */
function freeScreen() {
  const used = new Set(pultWindows().map((w) => w.pultScreen));
  let n = 1;
  while (used.has(n)) n++;
  return n;
}

function newWindow() {
  if (!config.server) return connect();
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
  // Started with a pultd that isn't there: offer the others.
  if (firstLoad) { firstLoad = false; connect(); }
  const html = `<body style="background:#000;color:#ccc;font:15px -apple-system,system-ui,sans-serif;display:grid;place-content:center;height:100vh;margin:0;text-align:center;cursor:default">
    <div><div style="font-size:22px;color:#fff;margin-bottom:8px">Can't reach pultd</div>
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
    detail: 'The show keeps running on pultd.',
  }) === 0;
}

// ---- Connect: pultds found on the network, or an address ----

let connectWindow = null;
let stopBrowsing = null;
const found = new Map();

function connect() {
  if (connectWindow) return connectWindow.focus();
  connectWindow = new BrowserWindow({
    width: 520, height: 440, resizable: false, minimizable: false, fullscreenable: false,
    title: 'Connect to pultd', backgroundColor: '#111111',
    webPreferences: { preload: path.join(__dirname, 'connect-preload.js') },
  });
  connectWindow.loadFile(path.join(__dirname, 'connect.html'));
  connectWindow.webContents.on('did-finish-load', sendFound);
  connectWindow.on('closed', () => {
    connectWindow = null;
    stopBrowsing?.(); stopBrowsing = null; found.clear();
    if (!config.server && !pultWindows().length) app.quit();
  });
  // pultd announces itself as _pult._tcp (crates/pultd/src/announce.rs).
  const { Bonjour } = require('bonjour-service');
  const bonjour = new Bonjour();
  const b = bonjour.find({ type: 'pult' });
  stopBrowsing = () => { b.stop(); bonjour.destroy(); };
  b.on('up', (s) => {
    const ip = (s.addresses ?? []).find((a) => /^\d+\.\d+\.\d+\.\d+$/.test(a));
    if (!ip) return;
    found.set(s.fqdn, { name: s.name, show: s.txt?.show ?? '', url: `http://${ip}:${s.port}/` });
    sendFound();
  });
  b.on('down', (s) => { found.delete(s.fqdn); sendFound(); });
  findLocal();
}
// A pultd on this Mac that listens only on loopback doesn't announce itself
// (announce.rs), so look for one on the default port: "This Mac". Later this
// row can also start a pultd when none runs.
async function findLocal() {
  try {
    const r = await fetch('http://127.0.0.1:7400/debug', { signal: AbortSignal.timeout(1500) });
    if (!connectWindow || !(await r.text()).includes('<title>Pult engine')) return;
    found.set('local', { name: 'This Mac', show: '', url: 'http://127.0.0.1:7400/', local: true });
    sendFound();
  } catch {}
}
function sendFound() {
  // One that announces itself from this Mac is already listed under its address.
  const mine = new Set(Object.values(os.networkInterfaces()).flat().map((i) => i.address));
  const list = [...found.values()].filter((p, _i, all) =>
    !p.local || !all.some((q) => !q.local && mine.has(new URL(q.url).hostname)));
  connectWindow?.webContents.send('pult:found', {
    current: config.server,
    found: list.sort((a, b) => (b.local ?? false) - (a.local ?? false) || a.name.localeCompare(b.name)),
  });
}
ipcMain.on('pult:connect', (e, url) => {
  if (!connectWindow || e.sender !== connectWindow.webContents) return;
  let u;
  try { u = new URL(/^\w+:\/\//.test(url) ? url : 'http://' + url); } catch { return; }
  if (!/^https?:$/.test(u.protocol)) return;
  if (!u.port && u.protocol === 'http:') u.port = '7400';
  config.server = u.origin + '/';
  save();
  connectWindow.close();
  if (u.origin !== origin) { app.relaunch(); quit(); }
  else for (const w of pultWindows()) w.webContents.loadURL(pultUrl(w.pultScreen));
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

const touch = {
  proc: null,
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
    p.on('exit', () => { if (this.proc === p) this.proc = null; menu(); });
    p.stdin.on('error', () => {});
    for (const w of pultWindows()) this.attach(w);
    this.rects();
    this.pairs();
  },
  stop() { const p = this.proc; this.proc = null; this.screens = []; p?.kill(); },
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
  /** { type, first, fingers: [[id, x, y]] } in global points; or a list of touchscreens, or a pairing touch. */
  event({ type, first, fingers, screens, key }) {
    if (type === 'screens') { this.screens = screens; return menu(); }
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
  const connectItem = { label: 'Connect…', accelerator: 'CmdOrCtrl+,', click: connect };
  const askItem = { label: 'Ask Before Quit or Close', type: 'checkbox', checked: config.askQuit, click: (i) => { config.askQuit = i.checked; save(); } };
  Menu.setApplicationMenu(Menu.buildFromTemplate([
    ...(mac ? [{ label: 'Pult', submenu: [
      { role: 'about' }, { type: 'separator' }, connectItem,
      ...(touch.available() ? [{ label: 'Touchscreens', submenu: [
        { label: 'Touchscreen Driver', type: 'checkbox', checked: !!touch.proc, click: (i) => {
          config.touch = i.checked; save(); if (i.checked) touch.start(); else touch.stop(); menu();
        } },
        { type: 'separator' },
        ...(touch.screens.length ? touch.screens.map((t) => ({
          label: `${t.name} → ${screen.getAllDisplays().find((d) => d.id === t.display)?.label || 'no display'}`, enabled: false,
        })) : [{ label: touch.proc ? 'No touchscreen connected' : 'Driver off', enabled: false }]),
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
      { label: 'Reload', accelerator: 'CmdOrCtrl+Shift+R', enabled: !!pult, click: () => pult.webContents.loadURL(pultUrl(pult.pultScreen)) },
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
  if (pultWindows().length && !ask('Quit Pult?', 'Quit')) return e.preventDefault();
  save();
  quitting = true;
});

if (!app.requestSingleInstanceLock()) app.quit();
else {
  // Opened again (Dock, Finder): show the windows; with none, make one.
  app.on('second-instance', () => {
    const ws = pultWindows();
    if (!ws.length) return newWindow();
    for (const w of ws) { if (w.isMinimized()) w.restore(); w.show(); }
    ws[0].focus();
  });
  app.whenReady().then(() => {
    permissions();
    powerSaveBlocker.start('prevent-display-sleep');
    for (const e of ['display-added', 'display-removed', 'display-metrics-changed']) screen.on(e, () => { touch.pairs(); touch.rects(); menu(); });
    touch.start();
    menu();
    if (!config.server) return connect();
    for (const s of config.windows.length ? config.windows : [{ screen: 1 }]) openWindow(s.screen, s);
    save();
  });
  app.on('activate', () => { if (!pultWindows().length && !connectWindow) newWindow(); });
  // Closing the last window keeps the app running on a Mac, like other Mac apps.
  app.on('window-all-closed', () => { if (!mac) quit(); });
}
