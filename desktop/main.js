// Pult as its own app. Every window is one Pult screen (?screen=N) on the
// pultd set under Pult > Server address. The windows, their places and full
// screen are restored on the next start. On a Mac the touch driver
// (scripts/touch-mac.swift, built into the app) runs inside it and hands
// fingers straight to the Pult window under them.
const { app, BrowserWindow, Menu, ipcMain, powerSaveBlocker, screen, session, shell } = require('electron');
const { spawn } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');

app.setName('Pult');
const configFile = path.join(app.getPath('userData'), 'pult.json');

/** { server, touch, windows: [{ screen, bounds, fullScreen }] } */
function readConfig() {
  try { return { touch: true, windows: [], ...JSON.parse(fs.readFileSync(configFile, 'utf8')) }; }
  catch { return { server: '', touch: true, windows: [] }; }
}
const config = readConfig();
let quitting = false;

function save() {
  if (!quitting) config.windows = pultWindows().map(state);
  fs.mkdirSync(path.dirname(configFile), { recursive: true });
  fs.writeFileSync(configFile, JSON.stringify(config, null, 2));
}
const pultWindows = () => BrowserWindow.getAllWindows().filter((w) => !w.isDestroyed() && w.pultScreen);
const state = (w) => ({ screen: w.pultScreen, bounds: w.isFullScreen() ? w.pultBounds : w.getBounds(), fullScreen: w.isFullScreen() });

// pultd over plain http on the LAN is not a secure context; Web MIDI, WebHID
// and wake lock need one. Has to be set before the app is ready.
const origin = (() => { try { return new URL(config.server).origin; } catch { return null; } })();
if (origin?.startsWith('http:')) app.commandLine.appendSwitch('unsafely-treat-insecure-origin-as-secure', origin);

// ---- Windows ----

function pultUrl(n) {
  const u = new URL(config.server);
  u.searchParams.set('screen', String(n));
  return u.toString();
}

/** Bounds that are on a connected display, else the middle of the main one. */
function onScreen(b) {
  if (b && screen.getAllDisplays().some((d) => {
    const a = d.workArea;
    return b.x < a.x + a.width - 50 && b.x + b.width > a.x + 50 && b.y >= a.y - 10 && b.y < a.y + a.height - 50;
  })) return b;
  const a = screen.getPrimaryDisplay().workArea;
  const width = Math.min(1280, a.width), height = Math.min(800, a.height);
  return { x: a.x + Math.round((a.width - width) / 2), y: a.y + Math.round((a.height - height) / 2), width, height };
}

function openWindow(n, saved = {}) {
  const b = onScreen(saved.bounds);
  const w = new BrowserWindow({
    ...b, minWidth: 400, minHeight: 300, backgroundColor: '#000000', title: `Pult · Screen ${n}`,
    webPreferences: { preload: path.join(__dirname, 'preload.js') },
  });
  w.pultScreen = n;
  w.pultBounds = b;
  const wc = w.webContents;
  wc.setVisualZoomLevelLimits(1, 1);  // no pinch zoom
  wc.setWindowOpenHandler(({ url }) => { if (/^https?:/.test(url)) shell.openExternal(url); return { action: 'deny' }; });
  wc.on('will-navigate', (e, url) => { if (new URL(url).origin !== origin) { e.preventDefault(); shell.openExternal(url); } });
  w.on('page-title-updated', (e) => e.preventDefault());
  // The screen number changes inside Pult too (Menu > Screen).
  wc.on('did-navigate-in-page', (_e, url) => {
    const s = parseInt(new URL(url).searchParams.get('screen') ?? '');
    if (s >= 1 && s !== w.pultScreen) { w.pultScreen = s; w.setTitle(`Pult · Screen ${s}`); save(); menu(); }
  });
  wc.on('did-fail-load', (_e, code, desc, url, main) => { if (main && code !== -3) showOffline(w, desc); });
  const keep = () => { if (!w.isFullScreen() && !w.isMinimized()) w.pultBounds = w.getBounds(); save(); touch.rects(); };
  w.on('moved', keep);
  w.on('resized', keep);
  w.on('enter-full-screen', () => { save(); touch.rects(); });
  w.on('leave-full-screen', () => { save(); touch.rects(); });
  w.on('show', () => touch.rects());
  w.on('hide', () => touch.rects());
  // Off a Mac, closing the last window quits: it comes back on the next start.
  w.on('close', () => { if (process.platform !== 'darwin' && pultWindows().length === 1 && !quitting) { save(); quitting = true; } });
  w.on('closed', () => { if (!quitting) save(); touch.rects(); menu(); });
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
  if (!config.server) return askServer();
  // On the display the mouse is on, a little down from the window in front.
  const f = BrowserWindow.getFocusedWindow();
  const a = screen.getDisplayNearestPoint(screen.getCursorScreenPoint()).workArea;
  const b = f && !f.isFullScreen() ? { ...f.getBounds(), x: f.getBounds().x + 30, y: f.getBounds().y + 30 } : { x: a.x + 60, y: a.y + 40, width: Math.min(1280, a.width - 120), height: Math.min(800, a.height - 80) };
  openWindow(freeScreen(), { bounds: b }).focus();
  save();
}

function showOffline(w, why) {
  const html = `<body style="background:#000;color:#ccc;font:15px -apple-system,sans-serif;display:grid;place-content:center;height:100vh;margin:0;text-align:center">
    <div><div style="font-size:22px;color:#fff;margin-bottom:8px">Can't reach pultd</div>
    <div>${config.server.replace(/[<>&"]/g, '')}<br>${String(why).replace(/[<>&"]/g, '')}</div>
    <div style="margin-top:14px;color:#888">Trying again every 3 seconds. Pult &gt; Server address… changes it.</div></div></body>`;
  w.webContents.loadURL('data:text/html;charset=utf-8,' + encodeURIComponent(html));
  setTimeout(() => { if (!w.isDestroyed()) w.webContents.loadURL(pultUrl(w.pultScreen)); }, 3000);
}

// ---- Server address ----

let askWindow = null;
function askServer() {
  if (askWindow) return askWindow.focus();
  askWindow = new BrowserWindow({
    width: 460, height: 230, resizable: false, minimizable: false, title: 'Server address', backgroundColor: '#111111',
    webPreferences: { preload: path.join(__dirname, 'preload.js') },
  });
  askWindow.loadFile(path.join(__dirname, 'server.html'), { query: { server: config.server || 'http://192.168.178.133:7400' } });
  askWindow.on('closed', () => { askWindow = null; if (!config.server && !BrowserWindow.getAllWindows().length) app.quit(); });
}
ipcMain.on('pult:server', (e, url) => {
  if (!askWindow || e.sender !== askWindow.webContents) return;
  let u;
  try { u = new URL(/^\w+:\/\//.test(url) ? url : 'http://' + url); } catch { return; }
  config.server = u.origin + '/';
  save();
  askWindow.close();
  // The secure-origin switch is read at start, so a new address restarts.
  if (u.origin !== origin) { app.relaunch(); quit(); }
});

// ---- Controllers: allow MIDI, HID, wake lock and full screen for pultd ----

function permissions() {
  const s = session.defaultSession;
  const ours = (url) => { try { return new URL(url).origin === origin; } catch { return false; } };
  s.setPermissionRequestHandler((wc, _perm, cb) => cb(ours(wc.getURL())));
  s.setPermissionCheckHandler((_wc, _perm, requesting) => ours(requesting));
  s.setDevicePermissionHandler((d) => ours(d.origin));
  // requestDevice: Pult asks only for controllers it knows, so take them all
  // without a chooser (Electron has none). Electron grants one per call; the
  // rest come back through getDevices once allowed.
  s.on('select-hid-device', (e, details, cb) => { e.preventDefault(); cb(details.deviceList[0]?.deviceId ?? ''); });
  // pultd's self-made certificate on https://<ip>:7443.
  app.on('certificate-error', (e, _wc, url, _err, _cert, cb) => { if (ours(url)) { e.preventDefault(); cb(true); } else cb(false); });
}

// ---- Touch driver (Mac) ----

const touch = {
  proc: null,
  binary: path.join(process.resourcesPath, 'touch-mac'),
  available() { return process.platform === 'darwin' && fs.existsSync(this.binary); },
  start() {
    if (this.proc || !config.touch || !this.available()) return;
    const p = spawn(this.binary, ['--pult'], { stdio: ['pipe', 'pipe', 'inherit'] });
    this.proc = p;
    let rest = '';
    p.stdout.on('data', (d) => {
      const lines = (rest + d).split('\n');
      rest = lines.pop();
      for (const l of lines) if (l.startsWith('@')) this.event(JSON.parse(l.slice(1))); else if (l) console.log('touch:', l);
    });
    p.on('exit', () => { if (this.proc === p) this.proc = null; menu(); });
    p.stdin.on('error', () => {});
    for (const w of BrowserWindow.getAllWindows()) this.attach(w);
    this.rects();
  },
  stop() { this.proc?.kill(); this.proc = null; },
  /** Tells the driver where the Pult windows' pages are (global points). */
  rects() {
    if (!this.proc) return;
    const r = pultWindows().filter((w) => w.isVisible() && !w.isMinimized())
      .map((w) => { const b = w.getContentBounds(); return [b.x, b.y, b.width, b.height].join(' '); });
    this.proc.stdin.write(r.join(';') + '\n');
  },
  /** Touches go in through the DevTools protocol, as real touches. */
  attach(w) {
    if (!this.proc || w.pultTouch || !w.pultScreen) return;
    const dbg = w.webContents.debugger;
    try { dbg.attach('1.3'); } catch { return; }
    w.pultTouch = true;
    const on = () => dbg.sendCommand('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 10 }).catch(() => {});
    on();
    w.webContents.on('did-finish-load', on);
  },
  target: null,
  /** { type, first, fingers: [[id, x, y]] } from the driver, global points. */
  event({ type, first, fingers }) {
    if (first || !this.target || this.target.isDestroyed()) {
      const [, x, y] = fingers[0] ?? [];
      this.target = BrowserWindow.getAllWindows().find((w) => {
        const b = w.getContentBounds();
        return w.pultTouch && x >= b.x && x < b.x + b.width && y >= b.y && y < b.y + b.height;
      }) ?? null;
      if (this.target && first) this.target.focus();
    }
    const w = this.target;
    if (!w) return;
    const b = w.getContentBounds(), k = w.webContents.getZoomFactor();
    const touchPoints = fingers.map(([id, x, y]) => ({ id, x: (x - b.x) / k, y: (y - b.y) / k }));
    w.webContents.debugger.sendCommand('Input.dispatchTouchEvent', { type, touchPoints }).catch(() => {});
    if (type === 'touchEnd' && !fingers.length || type === 'touchCancel') this.target = null;
  },
};

// ---- Menu ----

function menu() {
  const f = BrowserWindow.getFocusedWindow();
  const mac = process.platform === 'darwin';
  const open = pultWindows().sort((a, b) => a.pultScreen - b.pultScreen);
  Menu.setApplicationMenu(Menu.buildFromTemplate([
    ...(mac ? [{ label: 'Pult', submenu: [
      { role: 'about' }, { type: 'separator' },
      { label: 'Server address…', accelerator: 'Cmd+,', click: askServer },
      ...(touch.available() ? [{ label: 'Touchscreen driver', type: 'checkbox', checked: !!touch.proc, click: (i) => {
        config.touch = i.checked; save(); if (i.checked) touch.start(); else touch.stop(); menu();
      } }] : []),
      { type: 'separator' }, { role: 'hide' }, { role: 'hideOthers' }, { type: 'separator' }, { role: 'quit' },
    ] }] : []),
    { label: 'File', submenu: [
      { label: 'New Window', accelerator: 'CmdOrCtrl+N', click: newWindow },
      { label: 'Close Window', accelerator: 'CmdOrCtrl+W', role: 'close' },
      ...(mac ? [] : [{ label: 'Server address…', click: askServer }, { type: 'separator' }, { role: 'quit' }]),
    ] },
    { label: 'Edit', submenu: [{ role: 'undo' }, { role: 'redo' }, { type: 'separator' }, { role: 'cut' }, { role: 'copy' }, { role: 'paste' }, { role: 'selectAll' }] },
    { label: 'View', submenu: [
      { label: 'Reload', accelerator: 'CmdOrCtrl+R', click: () => f?.pultScreen && f.webContents.loadURL(pultUrl(f.pultScreen)) },
      { role: 'toggleDevTools' }, { type: 'separator' },
      { role: 'togglefullscreen' },
      { label: 'Move to Next Display', accelerator: 'CmdOrCtrl+Shift+D', enabled: !!f && screen.getAllDisplays().length > 1, click: () => nextDisplay(f) },
    ] },
    { label: 'Window', submenu: [
      { role: 'minimize' }, { role: 'zoom' }, ...(mac ? [{ role: 'front' }] : []), { type: 'separator' },
      ...open.map((w) => ({ label: `Screen ${w.pultScreen}`, type: 'checkbox', checked: w === f, click: () => w.focus() })),
    ] },
  ]));
}

/** Same size and spot, on the next display; full screen stays full screen. */
function nextDisplay(w) {
  const all = screen.getAllDisplays();
  const here = screen.getDisplayMatching(w.getBounds());
  const to = all[(all.findIndex((d) => d.id === here.id) + 1) % all.length].workArea, from = here.workArea;
  const b = w.pultBounds;
  const width = Math.min(b.width, to.width), height = Math.min(b.height, to.height);
  const nb = { x: to.x + Math.min(b.x - from.x, to.width - width), y: to.y + Math.min(b.y - from.y, to.height - height), width, height };
  const full = w.isFullScreen();
  const move = () => { w.setBounds(nb); w.pultBounds = nb; if (full) setTimeout(() => w.setFullScreen(true), 50); save(); };
  if (full) { w.once('leave-full-screen', move); w.setFullScreen(false); } else move();
}

// ---- App ----

function quit() { quitting = true; save(); app.quit(); }
app.on('before-quit', () => { if (!quitting) { save(); quitting = true; } });

if (!app.requestSingleInstanceLock()) app.quit();
else {
  // Started again (Dock, Finder): show the windows; none open makes one.
  app.on('second-instance', () => {
    const ws = BrowserWindow.getAllWindows();
    if (ws.length) ws.forEach((w) => { if (w.isMinimized()) w.restore(); w.show(); }), ws[0].focus(); else newWindow();
  });
  app.whenReady().then(() => {
    permissions();
    powerSaveBlocker.start('prevent-display-sleep');
    touch.start();
    menu();
    if (!config.server) return askServer();
    const saved = config.windows.length ? config.windows : [{ screen: 1 }];
    for (const s of saved) openWindow(s.screen, s);
    save();
  });
  app.on('activate', () => { if (!BrowserWindow.getAllWindows().length) newWindow(); });
  // Closing the last window keeps the app on a Mac, like other Mac apps.
  app.on('window-all-closed', () => { if (process.platform !== 'darwin') quit(); });
}
