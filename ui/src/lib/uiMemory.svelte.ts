// What this screen looked like before a reload (Moriz, 15 Dec): scroll
// positions inside windows, list cursors and the open Menu page. Kept in
// this browser per screen number (localStorage), never in the show: it is
// how the operator left the screen, not show data. The current view and
// the windows are already in the show (lib/screen.svelte.ts).
//
// Scroll keys: `<view>:<window id>:<window type>` + the child-index path of
// the scrolled element inside the window body, so every view keeps its own
// positions. Restoring waits until the window's content is tall enough
// (the show arrives after the page loads), and gives up when the operator
// touches the window first.

type Mem = { scroll: Record<string, [number, number]>; cursor: Record<string, string>; active?: string; menu?: string | null };

const MAX = 300;
const storageKey = (n: number) => `pult.uiState.${n}`;
let screen = 1;
let mem: Mem = load();
let timer: ReturnType<typeof setTimeout> | undefined;


function load(): Mem {
  try {
    const v = JSON.parse(localStorage.getItem(storageKey(screen)) ?? 'null');
    if (v && typeof v === 'object') return { scroll: v.scroll ?? {}, cursor: v.cursor ?? {}, active: v.active, menu: v.menu ?? null };
  } catch { /* private mode / bad JSON */ }
  return { scroll: {}, cursor: {} };
}

function flush() {
  clearTimeout(timer);
  timer = undefined;
  try { localStorage.setItem(storageKey(screen), JSON.stringify(mem)); } catch { /* private mode / full */ }
}
function save() {
  if (timer === undefined) timer = setTimeout(flush, 300);
}
if (typeof window !== 'undefined') window.addEventListener('pagehide', () => { if (timer !== undefined) flush(); });

/** Oldest entries go first once a map grows past MAX. */
function put<T>(m: Record<string, T>, k: string, v: T) {
  delete m[k];
  m[k] = v;
  const ks = Object.keys(m);
  for (let i = 0; i < ks.length - MAX; i++) delete m[ks[i]];
}

export const uiMemory = {
  /** The screen number changed: remember per screen. */
  setScreen(n: number) {
    if (n === screen) return;
    if (timer !== undefined) flush();
    screen = n;
    mem = load();
  },
  get menu() { return mem.menu ?? null; },
  setMenu(m: string | null) { if ((mem.menu ?? null) === m) return; mem.menu = m; save(); },
  cursor(key: string): string | undefined { return mem.cursor[key]; },
  setCursor(key: string, item: string | undefined) {
    if (item === undefined) { if (!(key in mem.cursor)) return; delete mem.cursor[key]; } else if (mem.cursor[key] === item) return; else put(mem.cursor, key, item);
    save();
  },
  get activeCursor() { return mem.active; },
  setActiveCursor(key: string | undefined) { if (mem.active === key) return; mem.active = key; save(); },
};

/** Child-index path of `el` inside `root` ('' = root itself). */
export function pathIn(root: Element, el: Element): string | null {
  const out: number[] = [];
  for (let e: Element | null = el; e && e !== root; e = e.parentElement) {
    const p: Element | null = e.parentElement;
    if (!p) return null;
    out.push(Array.prototype.indexOf.call(p.children, e));
  }
  return out.reverse().join('.');
}
function byPath(root: Element, path: string): HTMLElement | null {
  let e: Element | undefined = root;
  if (path) for (const i of path.split('.')) { e = e?.children[+i]; if (!e) return null; }
  return e as HTMLElement;
}

/** Key of a list inside a kept window: the window's key + its place among the window's lists. */
export function listKey(node: HTMLElement): string | undefined {
  const host = node.closest<HTMLElement>('[data-keep]');
  if (!host?.dataset.keep) return undefined;
  const i = [...host.querySelectorAll('[data-list-cursor]')].indexOf(node);
  return `${host.dataset.keep}#${i < 0 ? 0 : i}`;
}

/** `use:keepScroll={key}` on a window body: remembers and restores the scroll of everything inside it. */
export function keepScroll(node: HTMLElement, key: string) {
  let k = key;
  let stop: (() => void) | null = null;
  node.dataset.keep = k;

  function onScroll(e: Event) {
    const t = e.target;
    if (!(t instanceof HTMLElement) || !node.contains(t)) return;
    const p = pathIn(node, t);
    if (p === null) return;
    put(mem.scroll, `${k}|${p}`, [Math.round(t.scrollTop), Math.round(t.scrollLeft)]);
    save();
  }

  function restore() {
    stop?.();
    const pre = `${k}|`;
    const todo = new Map(Object.entries(mem.scroll).filter(([s]) => s.startsWith(pre)).map(([s, v]) => [s.slice(pre.length), v] as const));
    if (!todo.size) return;
    const until = performance.now() + 5000;
    let raf = 0;
    const quit = () => { cancelAnimationFrame(raf); node.removeEventListener('pointerdown', quit, true); node.removeEventListener('wheel', quit, true); node.removeEventListener('keydown', quit, true); stop = null; };
    node.addEventListener('pointerdown', quit, true);
    node.addEventListener('wheel', quit, true);
    node.addEventListener('keydown', quit, true);
    const tick = () => {
      for (const [p, [top, left]] of todo) {
        const el = byPath(node, p);
        if (!el) continue;
        // Wait until the content is there: setting it earlier would clamp to 0.
        if (el.scrollHeight - el.clientHeight < top - 1 || el.scrollWidth - el.clientWidth < left - 1) continue;
        el.scrollTop = top;
        el.scrollLeft = left;
        todo.delete(p);
      }
      if (todo.size && performance.now() < until) raf = requestAnimationFrame(tick);
      else quit();
    };
    stop = quit;
    raf = requestAnimationFrame(tick);
  }

  node.addEventListener('scroll', onScroll, { capture: true, passive: true });
  restore();
  return {
    update(nk: string) { if (nk === k) return; k = nk; node.dataset.keep = k; restore(); },
    destroy() { stop?.(); node.removeEventListener('scroll', onScroll, true); },
  };
}
