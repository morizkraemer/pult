// Pop-ups move by their title bar, to see what is behind them. The place is
// for this opening only: the next time the pop-up opens where it belongs.
import { startDrag } from './drag';

/** Keeps `at + d` on the screen: `lo`..`hi` is where the edge may be. */
export const keepIn = (at: number, d: number, lo: number, hi: number) => Math.min(Math.max(at + d, lo), Math.max(lo, hi)) - at;

/** use:movable on the pop-up; `handle` finds its title bar. Buttons and fields in the bar stay what they are. */
export function movable(el: HTMLElement, handle = ':scope > .ph') {
  let x = 0, y = 0;
  function down(e: PointerEvent) {
    const bar = el.querySelector<HTMLElement>(handle), t = e.target as Element;
    if (e.button !== 0 || !bar?.contains(t) || t.closest('button, input, select, a, label')) return;
    e.preventDefault();
    const r = el.getBoundingClientRect(), x0 = x, y0 = y, h = bar.offsetHeight;
    startDrag(bar, e, { move: (m) => {
      // Enough of the title bar stays in reach to pull it back.
      x = x0 + keepIn(r.left, m.clientX - e.clientX, 80 - r.width, innerWidth - 80);
      y = y0 + keepIn(r.top, m.clientY - e.clientY, 0, innerHeight - h);
      el.style.translate = `${x}px ${y}px`;
    } });
  }
  const bar = el.querySelector<HTMLElement>(handle);
  if (bar) { bar.style.touchAction = 'none'; bar.style.cursor = 'move'; }
  el.addEventListener('pointerdown', down);
  return { destroy: () => el.removeEventListener('pointerdown', down) };
}
