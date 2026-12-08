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
//                                                removed, button released
//                                                where the browser lost it)
//   - window blur               → end(null, true) (alt-tab, another app,
//                                                  devtools mid-drag)
//   - a mouse move with no button held → end(e, false): the button came up
//     somewhere the browser never told us about.
// Without these, a missed pointerup left the control glued to the cursor.
//
// Each call follows one pointer id, so several faders can move at once
// under several fingers.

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
    if (notify) h.end?.(e, cancelled);
  };
  function onMove(e: PointerEvent) {
    if (e.pointerId !== id) return;
    if (e.pointerType === 'mouse' && e.buttons === 0) { finish(e, false); return; }
    h.move?.(e);
  }
  function onUp(e: PointerEvent) { if (e.pointerId === id) finish(e, false); }
  function onCancel(e: PointerEvent) { if (e.pointerId === id) finish(e, true); }
  // lostpointercapture bubbles from children that held capture before: only
  // this element's own loss ends the gesture.
  function onLost(e: PointerEvent) { if (e.pointerId === id && e.target === el) finish(e, true); }
  function onBlur() { finish(null, true); }

  el.addEventListener('pointermove', onMove as EventListener);
  el.addEventListener('pointerup', onUp as EventListener);
  el.addEventListener('pointercancel', onCancel as EventListener);
  el.addEventListener('lostpointercapture', onLost as EventListener);
  win?.addEventListener('blur', onBlur);
  return { pointerId: id, stop: () => finish(null, true, false) };
}
