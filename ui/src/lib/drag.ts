// One drag gesture of one pointer (mouse, pen or finger), shared by every
// draggable control: faders, encoders, phaser curve points, layout view,
// window move and resize.
//
// The control captures the pointer, so the drag keeps following it outside
// the control's window and outside the browser. The gesture always ends,
// exactly once, on whichever comes first:
//   - pointerup                 → end(e, false)
//   - pointercancel             → end(e, true)
//   - lostpointercapture        → end(e, true)  (capture taken away, element
//                                                removed), but end(e, false)
//                                                when the mouse button is
//                                                already up: the browser saw
//                                                the release first
//   - window blur               → end(null, true) (alt-tab, another app,
//                                                  devtools mid-drag)
//   - a mouse move with no button held → end(e, false): the button came up
//     somewhere the browser never told us about.
// Without these, a missed pointerup left the control glued to the cursor.
//
// A normal end (pointerup, or the no-button move) is where the pointer was
// let go. When that is somewhere else than the last move, move() gets it
// first, so the drag lands where it was released. A fast flick can reach us
// as one small move and then the release far away; before this, the far part
// was dropped and a window resize snapped back to its old size.
//
// Each call follows one pointer id, so several faders can move at once
// under several fingers.

/** How far (px, x + y) a press may travel and still count as a tap. A finger
 *  on a touchscreen wobbles 10-20 px; 6 px made pool title taps (window
 *  settings) almost impossible on touch. Moving a window needs half a cell
 *  (~34 px), so this never gets in the way of a drag. */
export const TAP_SLOP = 24;

export type DragEnd = (e: PointerEvent | null, cancelled: boolean) => void;

export interface DragHandlers {
  move?: (e: PointerEvent) => void;
  end?: DragEnd;
}

/** What the helper needs from the element; an Element satisfies it. */
export interface DragTarget extends EventTarget {
  setPointerCapture?(id: number): void;
  hasPointerCapture?(id: number): boolean;
  releasePointerCapture?(id: number): void;
}

export interface Drag {
  readonly pointerId: number;
  /** Ends the drag now (no end callback). */
  stop(): void;
}

export function startDrag(el: DragTarget, down: PointerEvent, h: DragHandlers,
  win: EventTarget | undefined = typeof window === 'undefined' ? undefined : window): Drag {
  const id = down.pointerId;
  let done = false;
  let lastX = down.clientX, lastY = down.clientY;
  try { el.setPointerCapture?.(id); } catch { /* pointer already gone: the mouse-button check below still ends it */ }

  const finish = (e: PointerEvent | null, cancelled: boolean, notify = true) => {
    if (done) return;
    done = true;
    el.removeEventListener('pointermove', onMove as EventListener);
    el.removeEventListener('pointerup', onUp as EventListener);
    el.removeEventListener('pointercancel', onCancel as EventListener);
    el.removeEventListener('lostpointercapture', onLost as EventListener);
    win?.removeEventListener('blur', onBlur);
    try { if (el.hasPointerCapture?.(id)) el.releasePointerCapture?.(id); } catch { /* already released */ }
    if (notify && e && !cancelled && (e.clientX !== lastX || e.clientY !== lastY)) move(e);
    if (notify) h.end?.(e, cancelled);
  };
  const move = (e: PointerEvent) => { lastX = e.clientX; lastY = e.clientY; h.move?.(e); };
  function onMove(e: PointerEvent) {
    if (e.pointerId !== id) return;
    if (e.pointerType === 'mouse' && e.buttons === 0) { finish(e, false); return; }
    move(e);
  }
  function onUp(e: PointerEvent) { if (e.pointerId === id) finish(e, false); }
  function onCancel(e: PointerEvent) { if (e.pointerId === id) finish(e, true); }
  // lostpointercapture bubbles from children that held capture before: only
  // this element's own loss ends the gesture.
  // When the mouse button is already up (the browser saw the release before
  // telling us), it is a release where the pointer is, not a cancel.
  function onLost(e: PointerEvent) {
    if (e.pointerId !== id || e.target !== el) return;
    finish(e, !(e.pointerType === 'mouse' && e.buttons === 0));
  }
  function onBlur() { finish(null, true); }

  el.addEventListener('pointermove', onMove as EventListener);
  el.addEventListener('pointerup', onUp as EventListener);
  el.addEventListener('pointercancel', onCancel as EventListener);
  el.addEventListener('lostpointercapture', onLost as EventListener);
  win?.addEventListener('blur', onBlur);
  return { pointerId: id, stop: () => finish(null, true, false) };
}
