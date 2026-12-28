// Mouse wheel and trackpad scrolling as encoder clicks (0.01 of a turn each;
// Coarse makes a click 2 %, ui.encoderScale).
//
// Counting events loses most of a quick scroll: the browser joins what
// arrives within a frame into one event with a bigger distance, and macOS
// makes each notch longer the faster the wheel turns. So the distance
// counts, between a smallest and a largest step.
//
// Moriz set the numbers by hand on a Mac (28 Dec): slow 1 %, fast 100 %,
// limit 8 % per event in Coarse.

/** Pixels per click. macOS sends about 4 px for one slow notch and far more
 *  for a quick one; elsewhere a notch is always 100 to 120 px. */
const PX_MAC = 14, PX_OTHER = 100;
/** Some browsers send lines, three to a notch. */
const LINES = 3;
/** Fewest and most clicks from one event. */
const LEAST = 0.5, MOST = 4;
/** Shift: ten clicks. */
const SHIFT_CLICKS = 10;

const isMac = typeof navigator !== 'undefined' && /Mac/.test(navigator.platform);

/** Clicks of one wheel event, up = positive. */
export function wheelClicks(e: Pick<WheelEvent, 'deltaX' | 'deltaY' | 'deltaMode' | 'shiftKey'>, mac = isMac): number {
  // macOS turns Shift + wheel into sideways scrolling.
  const d = e.deltaY || (e.shiftKey ? e.deltaX : 0);
  if (!d) return 0;
  if (e.shiftKey) return -Math.sign(d) * SHIFT_CLICKS;
  const per = e.deltaMode === 0 ? (mac ? PX_MAC : PX_OTHER) : e.deltaMode === 1 ? LINES : 1;
  return -Math.sign(d) * Math.max(LEAST, Math.min(MOST, Math.abs(d) / per));
}
