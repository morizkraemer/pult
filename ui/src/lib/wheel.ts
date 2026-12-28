// Mouse wheel and trackpad scrolling as encoder clicks (0.01 of a turn each).

/** Clicks per scroll event. Measured by Moriz (28 Dec): the full range took
 *  two full scrolls in MA3 and seven in Pult at 1 % per event, so an event
 *  has to be 3.5 %; Coarse already doubles a click (ui.encoderScale). */
const CLICKS = 1.75;
/** Shift: ten clicks. */
const SHIFT_CLICKS = 10;
/** Outside macOS a notch is 100 to 120 px (three lines in some browsers),
 *  and quick notches arrive joined in one event. macOS changes the distance
 *  with the speed, so there the events are counted, as in the measurement. */
const NOTCH_PX = 100, NOTCH_LINES = 3;

const isMac = typeof navigator !== 'undefined' && /Mac/.test(navigator.platform);

/** Clicks of one wheel event, up = positive. */
export function wheelClicks(e: Pick<WheelEvent, 'deltaX' | 'deltaY' | 'deltaMode' | 'shiftKey'>, mac = isMac): number {
  // macOS turns Shift + wheel into sideways scrolling.
  const d = e.deltaY || (e.shiftKey ? e.deltaX : 0);
  if (!d) return 0;
  if (e.shiftKey) return -Math.sign(d) * SHIFT_CLICKS;
  const per = e.deltaMode === 0 ? NOTCH_PX : e.deltaMode === 1 ? NOTCH_LINES : 1;
  const notches = mac ? 1 : Math.max(1, Math.round(Math.abs(d) / per));
  return -Math.sign(d) * notches * CLICKS;
}
