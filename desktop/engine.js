// The engine (pultd) built into the app, for a Mac that is its own console:
// started from the splash card's "This Mac" row, stopped when the app quits.
// Its shows, fixture library and certificate live in the app's data folder
// (~/Library/Application Support/Pult/engine).
const { app } = require('electron');
const { spawn } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');

const PORT = 7400;
const URL_ = `http://127.0.0.1:${PORT}/`;

/** pultd and the built UI: in the app's Resources, or from the repo when run with `npm start`. */
function files() {
  const packaged = path.join(process.resourcesPath, 'engine');
  if (app.isPackaged) return { bin: path.join(packaged, 'pultd'), ui: path.join(packaged, 'ui') };
  const repo = path.join(__dirname, '..');
  const bin = ['release', 'debug'].map((p) => path.join(repo, 'target', p, 'pultd')).find((p) => fs.existsSync(p));
  return { bin, ui: path.join(repo, 'ui', 'dist') };
}

/** Whether a Pult engine answers on this Mac's port (ours or one started by hand). */
async function answers() {
  try {
    const r = await fetch(`${URL_}debug`, { signal: AbortSignal.timeout(1200) });
    return (await r.text()).includes('<title>Pult engine');
  } catch { return false; }
}

const engine = {
  url: URL_,
  proc: null,
  dir: path.join(app.getPath('userData'), 'engine'),
  /** Restarts after a crash; reset by a clean run of a minute. */
  crashes: 0,
  stopping: false,
  available() { const f = files(); return !!f.bin && fs.existsSync(f.bin) && fs.existsSync(f.ui); },
  running() { return !!this.proc; },
  answers,

  /** Starts pultd and resolves once it answers; rejects with what went wrong. */
  async start() {
    if (this.proc) return this.wait();
    if (await answers()) return;  // one already runs here
    const { bin, ui } = files();
    fs.mkdirSync(this.dir, { recursive: true });
    const log = fs.openSync(path.join(this.dir, 'engine.log'), 'a');
    // Listening on every interface: other screens (an iPad) can join, and it announces itself.
    const p = spawn(bin, ['--listen', `0.0.0.0:${PORT}`, '--ui', ui], { cwd: this.dir, stdio: ['ignore', log, log] });
    fs.closeSync(log);
    this.proc = p;
    this.stopping = false;
    const began = Date.now();
    p.on('exit', (code, sig) => {
      if (this.proc !== p) return;
      this.proc = null;
      if (this.stopping) return;
      // Crashed: start again, unless it keeps crashing.
      this.crashes = Date.now() - began > 60000 ? 1 : this.crashes + 1;
      console.warn(`engine stopped (${code ?? sig}), crash ${this.crashes}`);
      if (this.crashes <= 3) setTimeout(() => this.start().catch(() => {}), 1000);
    });
    return this.wait();
  },
  async wait() {
    for (let i = 0; i < 60; i++) {
      if (await answers()) return;
      if (!this.proc) break;
      await new Promise((r) => setTimeout(r, 250));
    }
    throw new Error(this.proc ? "didn't answer in 15 seconds" : `stopped, see ${path.join(this.dir, 'engine.log')}`);
  },
  /** Stops it cleanly (pultd saves on the way out); kills it after 5 s. */
  stop() {
    const p = this.proc;
    if (!p) return Promise.resolve();
    this.stopping = true;
    return new Promise((done) => {
      const t = setTimeout(() => p.kill('SIGKILL'), 5000);
      p.once('exit', () => { clearTimeout(t); done(); });
      p.kill('SIGTERM');
    });
  },
};

module.exports = { engine };
