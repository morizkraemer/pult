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
  /** Left-side page; 'num' only on a phone, where the pad has a page of its own. */
  page = $state<'keys' | 'options' | 'num'>('keys');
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

// ---- Layout (canvas board K3): the number pad stays put on the right; the
// left side has two pages, Keys (what you use every cue) and Options. Each
// page is sections of 5-wide rows, split by a gap, so a key is found by
// where it sits, not by reading 35 abbreviations.
export type Section = { name: string; keys: string[] };
export const POPUP_PAGES: Record<'keys' | 'options', Section[]> = {
  keys: [
    { name: 'Objects', keys: ['Fixture', 'Group', 'Preset', 'Sequ', 'Cue', 'Exec', 'Macro', 'Page', 'Attr', 'Select'] },
    { name: 'Functions', keys: ['Store', 'Update', 'Delete', 'Edit', 'Label', 'Copy', 'Move', 'Assign', 'Goto', 'Time'] },
    { name: 'Modes', keys: ['Blind', 'Prvw', 'Highlt', 'Freeze', 'Stomp'] },
  ],
  options: [
    { name: 'Store options', keys: ['/Remove', '/CueOnly', '/Filter', 'Block', 'Unblock'] },
    { name: 'Values', keys: ['Release', 'Invert', 'Align', 'Fade', 'Delay'] },
    { name: 'Selection', keys: ['If', 'Up', 'Down'] },
  ],
};
/** Number pad, 5 wide, Please across the bottom. */
export const POPUP_PAD = ['7', '8', '9', '+', 'Thru', '4', '5', '6', '-', 'At', '1', '2', '3', '.', 'Full',
  '0', 'Prev', 'Next', 'All', 'Oops', 'Go-', 'Off', 'Pause', 'Go+', 'Clear', 'Please'];
/** Names spelled out where the key is wide enough (L). */
export const LONG: Record<string, string> = { Sequ: 'Sequence', Exec: 'Executor', Prvw: 'Preview', Highlt: 'Highlight', Attr: 'Attribute' };
