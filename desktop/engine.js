// The engine on this Mac. Pult doesn't run it itself: Pult Engine, a small
// app of its own inside Pult.app, does (desktop/engine/PultEngine.swift).
// So the lights keep going when Pult crashes or quits, and an engine that
// runs always has its window. Pult only opens it, and asks it to quit.
//
// Without Pult Engine (npm start, Linux, Windows) Pult starts the repo's
// pultd itself, as a detached process, for trying things out.
const { app } = require('electron');
const { execFile, execFileSync, spawn } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');

const PORT = 7400;
const URL_ = `http://127.0.0.1:${PORT}/`;
const BUNDLE_ID = 'local.pult.engine';
const mac = process.platform === 'darwin';

const helper = () => path.join(process.resourcesPath, 'Pult Engine.app');
const openHelper = () => spawn('open', ['-g', '-a', helper()], { stdio: 'ignore', detached: true }).unref();
function devFiles() {
  const repo = path.join(__dirname, '..');
  const bin = ['release', 'debug'].map((p) => path.join(repo, 'target', p, 'pultd')).find((p) => fs.existsSync(p));
  return { bin, ui: path.join(repo, 'ui', 'dist') };
}

const engine = {
  url: URL_,
  /** The pultd this app started without Pult Engine. */
  devProc: null,

  /** Pult Engine is in the app, or (not packaged) the repo has a built pultd and UI. */
  available() {
    if (mac && app.isPackaged) return fs.existsSync(helper());
    const f = devFiles();
    return !!f.bin && fs.existsSync(f.ui);
  },

  /** Pult Engine's path when this app has it (a Mac build). */
  helper() { return mac && app.isPackaged && fs.existsSync(helper()) ? helper() : null; },
  /** Brings Pult Engine's window up (and so starts the engine if it is not running). */
  show() { spawn('open', ['-a', helper()], { stdio: 'ignore', detached: true }).unref(); },

  /** What runs on this Mac's port: `{pult, show, output, screens}`, or null. */
  async status() {
    try {
      const r = await fetch(`${URL_}status`, { signal: AbortSignal.timeout(1200) });
      const s = r.ok ? await r.json() : null;
      return s?.pult ? s : null;
    } catch { return null; }
  },

  /** Pult Engine is open (it may still be starting pultd). */
  appRunning() {
    if (this.devProc) return true;
    if (!mac) return false;
    try {
      return execFileSync('osascript', ['-e', `application id "${BUNDLE_ID}" is running`], { timeout: 3000 }).toString().trim() === 'true';
    } catch { return false; }
  },

  /** Opens Pult Engine (which starts pultd) and resolves once the engine answers. */
  async start() {
    if (await this.status()) return;
    if (mac && app.isPackaged) {
      // In the background: Pult's own windows stay in front.
      openHelper();
    } else {
      const { bin, ui } = devFiles();
      const dir = path.join(app.getPath('userData'), 'engine');
      fs.mkdirSync(dir, { recursive: true });
      const log = fs.openSync(path.join(dir, 'engine.log'), 'a');
      this.devProc = spawn(bin, ['--listen', `0.0.0.0:${PORT}`, '--ui', ui], { cwd: dir, stdio: ['ignore', log, log], detached: true });
      fs.closeSync(log);
      this.devProc.on('exit', () => { this.devProc = null; });
      this.devProc.unref();
    }
    for (let i = 0; i < 80; i++) {
      await new Promise((r) => setTimeout(r, 250));
      if (await this.status()) return;
    }
    throw new Error("the engine on this Mac didn't start");
  },

  /** Stops Pult Engine with SIGTERM: it stops pultd, which saves first, then quits without asking
   * (Pult has asked). A quit by Apple event would ask again: the Dock's Quit sends one too. */
  stop() {
    if (this.devProc) { this.devProc.kill('SIGTERM'); return; }
    if (mac) execFile('pkill', ['-TERM', '-f', 'Pult Engine.app/Contents/MacOS/'], () => {});
  },
};

module.exports = { engine };
