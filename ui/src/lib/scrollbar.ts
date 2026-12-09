// Pult's own scrollbar for list windows (sheets, pools, Patch, Menu lists).
//
// The browser's bar is hidden on the list. A rail is drawn in a gutter on
// the list's right edge (and bottom edge when columns overflow), so it never
// covers a cell. The rail:
//   - only shows while the list is longer than its window;
//   - starts below a sticky table header, with a header-coloured corner;
//   - stops above the window's resize corner when the view is unlocked;
//   - thumb drag = jump (a bubble names the first visible row and the range);
//   - tap the rail = one page up/down, tap near a tick = jump to that row;
//   - ticks: green = current/running row, yellow = selected rows.
// Swiping the list itself stays the browser's own scroll (with momentum).
//
// Sizes come from app.css (--sb-w, --sb-min), bigger on touch screens.

/** Thumb length and offset along a track, in px. Pure, for tests. */
export function thumbGeom(track: number, client: number, scroll: number, pos: number, min: number) {
  if (scroll <= client || track <= 0) return { len: track, off: 0 };
  const len = Math.min(track, Math.max(min, Math.round((track * client) / scroll)));
  const max = scroll - client;
  const off = Math.round(((track - len) * Math.min(max, Math.max(0, pos))) / max);
  return { len, off };
}

/** Scroll position for a thumb dragged by `d` px from a drag that started at `start`. */
export function dragScroll(start: number, d: number, track: number, len: number, client: number, scroll: number) {
  const room = track - len;
  const max = Math.max(0, scroll - client);
  if (room <= 0) return start;
  return Math.min(max, Math.max(0, start + (d * max) / room));
}

/** A tick within `reach` px of `y` on the track, the nearest one. */
export function nearestTick(ticks: number[], y: number, reach: number): number | null {
  let best: number | null = null;
  for (const t of ticks) if (Math.abs(t - y) <= reach && (best === null || Math.abs(t - y) < Math.abs(best - y))) best = t;
  return best;
}

/** Merges row spans that touch (within 2 px) into bands, sorted. Pure, for tests. */
export function bands(spans: { top: number; bot: number }[]) {
  const out: { top: number; bot: number }[] = [];
  for (const s of [...spans].sort((a, b) => a.top - b.top)) {
    const last = out[out.length - 1];
    if (last && s.top <= last.bot + 2) last.bot = Math.max(last.bot, s.bot);
    else out.push({ ...s });
  }
  return out;
}

export interface ScrollbarOptions {
  /** Ticks for current / selected rows. Default true. */
  marks?: boolean;
  /** Bubble text while dragging; default: first visible row and range. */
  label?: (first: number, last: number, count: number) => string;
}

const TICK_CUR = 'tr.cur, .tile.run';
const TICK_SEL = 'tr.hl, tr.sel, tr.lrn, .tile.sel';

function cssPx(name: string, fallback: number) {
  const v = parseFloat(getComputedStyle(document.documentElement).getPropertyValue(name));
  return Number.isFinite(v) ? v : fallback;
}

/** Screen px per CSS px of an element (CSS zoom on a window, font size small/large). */
function zoomOf(el: HTMLElement) {
  const w = el.offsetWidth;
  if (!w) return 1;
  const z = el.getBoundingClientRect().width / w;
  return z > 0.2 && z < 5 ? z : 1;
}

/**
 * Touch sizes (html.touch) follow the finger, not only the screen type: on
 * from the start on a touch screen (any-pointer: coarse), and switched by
 * the last pointer used, so a touch laptop or a touch monitor on a Mac gets
 * the big rail as soon as a finger touches it. Fires 'pult-touch' on change.
 */
let touchWatch = false;
function watchTouch() {
  if (touchWatch) return;
  touchWatch = true;
  const root = document.documentElement;
  const set = (on: boolean) => {
    if (root.classList.contains('touch') === on) return;
    root.classList.toggle('touch', on);
    dispatchEvent(new Event('pult-touch'));
  };
  set(matchMedia('(any-pointer: coarse)').matches);
  addEventListener('pointerdown', (e) => set(e.pointerType !== 'mouse'), { capture: true, passive: true });
}

export function scrollbar(node: HTMLElement, opts: ScrollbarOptions = {}) {
  watchTouch();
  let o = opts;
  const parent = node.parentElement;
  if (!parent) return {};
  if (getComputedStyle(parent).position === 'static') parent.style.position = 'relative';
  node.classList.add('sb-host');
  const cs = getComputedStyle(node);
  const pad = { r: parseFloat(cs.paddingRight) || 0, b: parseFloat(cs.paddingBottom) || 0 };

  const mk = (cls: string, inside: HTMLElement = parent) => {
    const e = document.createElement('div');
    e.className = cls;
    e.setAttribute('aria-hidden', 'true');
    inside.appendChild(e);
    return e;
  };
  const vRail = mk('sb-rail sb-v');
  const vCorner = mk('sb-corner', vRail);
  const vTrack = mk('sb-track', vRail);
  const vThumb = mk('sb-thumb', vTrack);
  const hRail = mk('sb-rail sb-h');
  const hTrack = mk('sb-track', hRail);
  const hThumb = mk('sb-thumb', hTrack);
  const bubble = mk('sb-bubble');
  const bText = mk('', bubble), bRange = mk('sb-range', bubble);
  vRail.hidden = hRail.hidden = bubble.hidden = true;

  let showV = false, showH = false, gutter = 10, ticks: { y: number; kind: 'cur' | 'sel'; top: number }[] = [];
  let corner = 0, trackV = 0, trackH = 0, raf = 0, dragging = false;

  function layout() {
    raf = 0;
    if (!node.isConnected) return;
    if (!vRail.isConnected) parent!.append(vRail, hRail, bubble);
    const zp = zoomOf(parent!), zn = zoomOf(node);
    gutter = cssPx('--sb-w', 10);
    const needV = node.scrollHeight > node.clientHeight + 1;
    const needH = node.scrollWidth > node.clientWidth + 1;
    if (needV !== showV || needH !== showH) {
      showV = needV; showH = needH;
      node.style.paddingRight = showV ? `${pad.r + gutter / zn}px` : '';
      node.style.paddingBottom = showH ? `${pad.b + gutter / zn}px` : '';
      // The padding changed the content's size: measure again next frame.
      schedule();
    }
    vRail.hidden = !showV;
    hRail.hidden = !showH;
    if (!showV && !showH) return;

    const g = gutter / zp; // rail size in the parent's units
    const top = node.offsetTop, left = node.offsetLeft, w = node.offsetWidth * (zn / zp), h = node.offsetHeight * (zn / zp);
    // Stop above the window's resize corner when it sits on our corner.
    let foot = 0;
    const win = node.closest('.win');
    const rz = win?.querySelector(':scope > .rz') as HTMLElement | null;
    if (rz) {
      const a = rz.getBoundingClientRect(), b = node.getBoundingClientRect();
      if (Math.abs(a.right - b.right) < 3 && Math.abs(a.bottom - b.bottom) < 3) foot = a.height / zp;
    }
    // Sticky table header: the rail starts below it, the corner wears its colour.
    corner = stickyHead() / zp;

    if (showV) {
      const bottomGap = Math.max(showH ? g : 0, foot);
      Object.assign(vRail.style, { top: `${top}px`, left: `${left + w - g}px`, width: `${g}px`, height: `${h - bottomGap}px` });
      vCorner.style.height = `${corner}px`;
      vRail.style.setProperty('--sb-corner', `${corner}px`);
      vCorner.hidden = corner === 0;
      trackV = h - bottomGap - corner;
    }
    if (showH) {
      const rightGap = Math.max(showV ? g : 0, foot);
      Object.assign(hRail.style, { top: `${top + h - g}px`, left: `${left}px`, width: `${w - rightGap}px`, height: `${g}px` });
      trackH = w - rightGap;
    }
    marks();
    place();
  }

  function marks() {
    ticks = [];
    for (const t of vTrack.querySelectorAll('.sb-tick')) t.remove();
    if (!showV || o.marks === false) return;
    const sh = node.scrollHeight, nb = node.getBoundingClientRect(), zn = zoomOf(node);
    const spans = (sel: string) => [...node.querySelectorAll(sel)].flatMap((el) => {
      const r = el.getBoundingClientRect();
      if (!r.height) return [];
      const top = (r.top - nb.top) / zn + node.scrollTop;
      return [{ top, bot: top + r.height / zn }];
    });
    // Rows next to each other make one mark, so 9 selected fixtures in a
    // row read as one block, not 9 stripes.
    for (const [sel, kind] of [[TICK_SEL, 'sel'], [TICK_CUR, 'cur']] as const) {
      for (const b of bands(spans(sel)).slice(0, 200)) {
        const y = (b.top / sh) * trackV, h = ((b.bot - b.top) / sh) * trackV;
        ticks.push({ y: y + h / 2, kind, top: b.top });
        const e = mk(`sb-tick ${kind}`, vTrack);
        e.style.top = `${y}px`;
        e.style.height = `${Math.max(kind === 'cur' ? 3 : 2, h)}px`;
      }
    }
  }

  function place() {
    if (showV) {
      const g = thumbGeom(trackV, node.clientHeight, node.scrollHeight, node.scrollTop, cssPx('--sb-min', 24));
      vThumb.style.height = `${g.len}px`;
      vThumb.style.transform = `translateY(${g.off}px)`;
    }
    if (showH) {
      const g = thumbGeom(trackH, node.clientWidth, node.scrollWidth, node.scrollLeft, cssPx('--sb-min', 24));
      hThumb.style.width = `${g.len}px`;
      hThumb.style.transform = `translateX(${g.off}px)`;
    }
    if (dragging) label();
  }

  // Rows (table rows or pool tiles) for the bubble text.
  function rows(): HTMLElement[] {
    const t = node.querySelector(':scope > table > tbody, :scope table > tbody');
    if (t) return [...t.children] as HTMLElement[];
    return [...node.querySelectorAll('.tile')] as HTMLElement[];
  }
  function label() {
    const list = rows();
    const nb = node.getBoundingClientRect();
    const top = nb.top + corner * zoomOf(parent!);
    let first = -1, last = -1;
    list.forEach((r, i) => {
      const b = r.getBoundingClientRect();
      const mid = (b.top + b.bottom) / 2;
      if (mid > top && mid < nb.bottom) { if (first < 0) first = i; last = i; }
    });
    let text: string, range = '';
    if (o.label) text = o.label(first, last, list.length);
    else if (first < 0) text = `${Math.round((100 * node.scrollTop) / Math.max(1, node.scrollHeight - node.clientHeight))} %`;
    else {
      const r = list[first];
      const parts = r.tagName === 'TR' ? [...r.children].slice(0, 2).map((c) => c.textContent?.trim() ?? '') : [r.textContent ?? ''];
      text = parts.join(' ').replace(/\s+/g, ' ').trim().slice(0, 36);
      range = `${first + 1}–${last + 1} of ${list.length}`;
    }
    bText.textContent = text;
    bRange.textContent = range;
    const tb = vThumb.getBoundingClientRect(), pb = parent!.getBoundingClientRect(), zp = zoomOf(parent!);
    bubble.style.top = `${(tb.top + tb.height / 2 - pb.top) / zp}px`;
    bubble.style.right = `${(pb.right - tb.left) / zp + 6}px`;
  }

  function schedule() { if (!raf) raf = requestAnimationFrame(layout); }

  /** Height in screen px of a table header that stays at the list's top. */
  function stickyHead() {
    // th is the sticky part (app.css), so it stays at the top while thead scrolls away.
    const head = node.querySelector('thead th') as HTMLElement | null;
    if (!head) return 0;
    const a = head.getBoundingClientRect(), b = node.getBoundingClientRect();
    return Math.abs(a.top - b.top) < 2 ? a.height : 0;
  }

  /** Thumb drag from pointer `e`, starting at scroll `s0`. */
  function drag(axis: 'v' | 'h', e: PointerEvent, s0: number) {
    const rail = axis === 'v' ? vRail : hRail, th = axis === 'v' ? vThumb : hThumb;
    rail.setPointerCapture(e.pointerId);
    th.classList.add('on');
    const zp = zoomOf(parent!);
    const p0 = axis === 'v' ? e.clientY : e.clientX;
    const len = axis === 'v' ? th.offsetHeight : th.offsetWidth;
    dragging = axis === 'v';
    if (dragging) { bubble.hidden = false; label(); }
    const move = (m: PointerEvent) => {
      if (m.pointerId !== e.pointerId) return;
      const d = ((axis === 'v' ? m.clientY : m.clientX) - p0) / zp;
      if (axis === 'v') node.scrollTop = dragScroll(s0, d, trackV, len, node.clientHeight, node.scrollHeight);
      else node.scrollLeft = dragScroll(s0, d, trackH, len, node.clientWidth, node.scrollWidth);
    };
    const end = (m: PointerEvent) => {
      if (m.pointerId !== e.pointerId) return;
      th.classList.remove('on');
      dragging = false;
      bubble.hidden = true;
      rail.removeEventListener('pointermove', move);
      rail.removeEventListener('pointerup', end);
      rail.removeEventListener('pointercancel', end);
      rail.removeEventListener('lostpointercapture', end);
    };
    rail.addEventListener('pointermove', move);
    rail.addEventListener('pointerup', end);
    rail.addEventListener('pointercancel', end);
    rail.addEventListener('lostpointercapture', end);
  }

  // A press anywhere on the rail (on touch also its grab zone, which reaches
  // into the list). On the thumb: drag it. Near a tick: jump to that row.
  // Elsewhere a finger grabs: the thumb jumps under it and follows; a mouse
  // click pages instead.
  function press(axis: 'v' | 'h') {
    return (e: PointerEvent) => {
      if (e.button !== 0 || (e.target as HTMLElement).classList.contains('sb-corner')) return;
      e.preventDefault();
      e.stopPropagation();
      const v = axis === 'v';
      const zp = zoomOf(parent!);
      const tr = (v ? vTrack : hTrack).getBoundingClientRect();
      const th = (v ? vThumb : hThumb).getBoundingClientRect();
      const at = v ? e.clientY : e.clientX;
      const lo = v ? th.top : th.left, hi = v ? th.bottom : th.right;
      const finger = e.pointerType !== 'mouse';
      const scroll = () => (v ? node.scrollTop : node.scrollLeft);
      if (at >= lo && at <= hi) { drag(axis, e, scroll()); return; }
      if (v) {
        const y = (at - tr.top) / zp;
        const near = nearestTick(ticks.map((t) => t.y), y, finger ? 14 : 4);
        if (near !== null) {
          const t = ticks.find((k) => k.y === near)!;
          node.scrollTo({ top: Math.max(0, t.top - node.clientHeight / 3) });
          return;
        }
      }
      if (finger) {
        // Put the thumb's middle under the finger, then drag from there.
        const track = v ? trackV : trackH, len = (hi - lo) / zp;
        const client = v ? node.clientHeight : node.clientWidth, size = v ? node.scrollHeight : node.scrollWidth;
        const want = (at - (v ? tr.top : tr.left)) / zp - len / 2;
        const s0 = dragScroll(0, want, track, len, client, size);
        if (v) node.scrollTop = s0; else node.scrollLeft = s0;
        drag(axis, e, s0);
        return;
      }
      const page = (at < lo ? -1 : 1) * (v ? node.clientHeight : node.clientWidth) * 0.9;
      node.scrollBy(v ? { top: page } : { left: page });
    };
  }

  const onV = press('v'), onH = press('h');
  vRail.addEventListener('pointerdown', onV);
  hRail.addEventListener('pointerdown', onH);
  const onScroll = () => place();
  node.addEventListener('scroll', onScroll, { passive: true });

  const ro = new ResizeObserver(schedule);
  ro.observe(node);
  ro.observe(parent);
  const watchKids = () => { for (const c of node.children) ro.observe(c); };
  watchKids();
  const mo = new MutationObserver((list) => {
    if (list.some((m) => m.type === 'childList' && m.target === node)) watchKids();
    schedule();
  });
  mo.observe(node, { childList: true, subtree: true, attributes: true, attributeFilter: ['class'] });
  const mq = matchMedia('(any-pointer: coarse)');
  const onMq = () => { showV = showH = false; node.style.paddingRight = node.style.paddingBottom = ''; schedule(); };
  mq.addEventListener('change', onMq);
  addEventListener('pult-touch', onMq);
  schedule();

  return {
    update(n: ScrollbarOptions = {}) { o = n; schedule(); },
    destroy() {
      cancelAnimationFrame(raf);
      ro.disconnect();
      mo.disconnect();
      mq.removeEventListener('change', onMq);
      removeEventListener('pult-touch', onMq);
      node.removeEventListener('scroll', onScroll);
      node.classList.remove('sb-host');
      node.style.paddingRight = node.style.paddingBottom = '';
      vRail.remove(); hRail.remove(); bubble.remove();
    },
  };
}

export interface FollowOptions {
  /** Changes when the current row changes (e.g. the cue index). */
  key: unknown;
  /** Scroll to the current row on change. The chip shows either way. */
  auto: boolean;
}

/** How long after the user's own scroll the list stops following. */
export const FOLLOW_PAUSE_MS = 5000;

/**
 * Keeps a list's current row (tr.cur) in view, for sheets. With `auto`
 * the list scrolls to it when `key` changes, unless the user scrolled in
 * the last 5 s. When the row is out of view a chip "↑ Current: Cue 12
 * Intro" floats at the list's top (or bottom); tap = scroll back to it.
 */
export function followCurrent(node: HTMLElement, opts: FollowOptions) {
  let o = opts;
  let lastUser = -Infinity;
  const parent = node.parentElement;
  if (!parent) return {};
  if (getComputedStyle(parent).position === 'static') parent.style.position = 'relative';
  const chip = document.createElement('button');
  chip.type = 'button';
  chip.className = 'sb-cur';
  chip.hidden = true;
  parent.appendChild(chip);

  const cur = () => node.querySelector('tr.cur') as HTMLElement | null;
  const headH = () => (node.querySelector('thead') as HTMLElement | null)?.offsetHeight ?? 0;
  /** Row's top and bottom in the list's scroll coordinates. */
  function span(r: HTMLElement) {
    const z = zoomOf(node), a = r.getBoundingClientRect(), b = node.getBoundingClientRect();
    const top = (a.top - b.top) / z + node.scrollTop;
    return { top, bot: top + a.height / z };
  }
  /** -1 above the view, 1 below, 0 in view. */
  function where(r: HTMLElement) {
    const { top, bot } = span(r);
    if (top < node.scrollTop + headH() - 2) return -1;
    if (bot > node.scrollTop + node.clientHeight + 2) return 1;
    return 0;
  }
  function goTo(r: HTMLElement) {
    node.scrollTo({ top: Math.max(0, span(r).top - headH() - (node.clientHeight - headH()) / 3) });
  }
  let raf = 0;
  function refresh() {
    raf = 0;
    if (!chip.isConnected) parent!.appendChild(chip);
    const r = cur();
    const w = r ? where(r) : 0;
    chip.hidden = !r || w === 0;
    if (!r || w === 0) return;
    const name = [...r.children].slice(0, 2).map((c) => c.textContent?.trim() ?? '').join(' ').replace(/\s+/g, ' ').slice(0, 32);
    chip.textContent = `${w < 0 ? '↑' : '↓'} Current: Cue ${name}`;
    const top = node.offsetTop, h = node.offsetHeight;
    chip.style.left = `${node.offsetLeft + (node.clientWidth) / 2}px`;
    chip.style.top = w < 0 ? `${top + headH() + 6}px` : `${top + h - 6}px`;
    chip.classList.toggle('below', w > 0);
  }
  const schedule = () => { if (!raf) raf = requestAnimationFrame(refresh); };
  const user = () => { lastUser = performance.now(); };
  chip.addEventListener('click', () => { const r = cur(); if (r) { goTo(r); lastUser = -Infinity; } });
  node.addEventListener('scroll', schedule, { passive: true });
  for (const ev of ['wheel', 'touchstart', 'pointerdown', 'keydown'] as const) node.addEventListener(ev, user, { passive: true });
  // The rail lives beside the list: a drag on it is the user's scroll too.
  const railDown = (e: Event) => { if ((e.target as HTMLElement).closest?.('.sb-rail')) user(); };
  parent.addEventListener('pointerdown', railDown, true);
  const ro = new ResizeObserver(schedule);
  ro.observe(node);

  function follow() {
    if (!o.auto || performance.now() - lastUser < FOLLOW_PAUSE_MS) { schedule(); return; }
    // After the DOM moved tr.cur.
    requestAnimationFrame(() => { const r = cur(); if (r && where(r) !== 0) goTo(r); schedule(); });
  }
  follow();

  return {
    update(n: FollowOptions) {
      const changed = n.key !== o.key;
      o = n;
      if (changed) follow(); else schedule();
    },
    destroy() {
      cancelAnimationFrame(raf);
      ro.disconnect();
      node.removeEventListener('scroll', schedule);
      for (const ev of ['wheel', 'touchstart', 'pointerdown', 'keydown'] as const) node.removeEventListener(ev, user);
      parent.removeEventListener('pointerdown', railDown, true);
      chip.remove();
    },
  };
}
