// The Command keys pop-up: the command section as a floating pop-up over the
// desk, opened from the Keys button on the command line (or a controller
// key). Not modal: pools, executors and sheets stay tappable underneath,
// so "Group 3 At" + tap a preset works with the pop-up open.
// Where it was dragged to is remembered per browser.

const KEY = 'pult.keysPopup';
type Saved = { open: boolean; x: number | null; y: number | null };

function load(): Saved {
  try { return { open: false, x: null, y: null, ...JSON.parse(localStorage.getItem(KEY) ?? '{}') }; }
  catch { return { open: false, x: null, y: null }; }
}

class KeysPopup {
  open = $state(false);
  /** Top-left corner after a drag; null = docked above the command line, right side. */
  x = $state<number | null>(null);
  y = $state<number | null>(null);
  constructor() {
    if (typeof localStorage === 'undefined') return;
    const s = load();
    this.open = s.open; this.x = s.x; this.y = s.y;
  }
  private save() {
    try { localStorage.setItem(KEY, JSON.stringify({ open: this.open, x: this.x, y: this.y })); } catch { /* private mode */ }
  }
  toggle() { this.open = !this.open; this.save(); }
  close() { this.open = false; this.save(); }
  moveTo(x: number, y: number) { this.x = x; this.y = y; this.save(); }
  /** Back to its place above the command line. */
  dock() { this.x = null; this.y = null; this.save(); }
}

export const keysPopup = new KeysPopup();
