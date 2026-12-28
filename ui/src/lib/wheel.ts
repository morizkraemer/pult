// Mouse wheel and trackpad scrolling as encoder clicks (0.01 of a turn each).
//
// Counting events loses most of a quick scroll: the browser joins what
// arrives within a frame into one event with a bigger distance, and macOS
// makes each notch longer the faster the wheel turns. So the distance counts
// too: a slow scroll is one click per event, a quick one several.

/** Pixels per click. macOS sends about 4 px for one slow notch and far more
 *  for a quick one; elsewhere a notch is always 100 to 120 px. 10 px and at
 *  most 10 clicks were a little too fast on quick scrolls (Moriz, 28 Dec). */
const PX_MAC = 14, PX_OTHER = 100;
/** Firefox can send lines, three to a notch. */
const LINES = 3;
/** Most clicks from one event, so a hard flick can still be stopped. */
const MOST = 7;

const isMac = typeof navigator !== 'undefined' && /Mac/.test(navigator.platform);

/** Clicks of one wheel event, up = positive. Shift = ten clicks a step. */
export function wheelClicks(e: Pick<WheelEvent, 'deltaX' | 'deltaY' | 'deltaMode' | 'shiftKey'>, mac = isMac): number {
  // macOS turns Shift + wheel into sideways scrolling.
  const d = e.deltaY || (e.shiftKey ? e.deltaX : 0);
  if (!d) return 0;
  if (e.shiftKey) return -Math.sign(d) * 10;
  const per = e.deltaMode === 0 ? (mac ? PX_MAC : PX_OTHER) : e.deltaMode === 1 ? LINES : 1;
  return -Math.sign(d) * Math.max(1, Math.min(MOST, Math.round(Math.abs(d) / per)));
}
