import { describe, expect, it } from 'vitest';
import { startDrag, type DragTarget } from './drag';

class FakeEl extends EventTarget implements DragTarget {
  captured = new Set<number>();
  setPointerCapture(id: number) { this.captured.add(id); }
  hasPointerCapture(id: number) { return this.captured.has(id); }
  releasePointerCapture(id: number) { this.captured.delete(id); }
}

function pe(type: string, pointerId: number, extra: { buttons?: number; pointerType?: string; x?: number; y?: number } = {}) {
  const e = new Event(type, { bubbles: true });
  Object.assign(e, { pointerId, buttons: extra.buttons ?? 1, pointerType: extra.pointerType ?? 'mouse', clientX: extra.x ?? 0, clientY: extra.y ?? 0 });
  return e as unknown as PointerEvent;
}

function setup(id = 1, pointerType = 'mouse') {
  const el = new FakeEl();
  const win = new EventTarget();
  const log: string[] = [];
  const d = startDrag(el, pe('pointerdown', id, { pointerType }), {
    move: () => log.push('move'),
    end: (e, cancelled) => log.push(cancelled ? `cancel:${e?.type ?? 'blur'}` : `end:${e?.type}`),
  }, win);
  return { el, win, log, d };
}

describe('startDrag', () => {
  it('captures the pointer and follows moves until pointerup', () => {
    const { el, log } = setup();
    expect(el.captured.has(1)).toBe(true);
    el.dispatchEvent(pe('pointermove', 1));
    el.dispatchEvent(pe('pointerup', 1));
    el.dispatchEvent(pe('pointermove', 1));
    expect(log).toEqual(['move', 'end:pointerup']);
    expect(el.captured.size).toBe(0);
  });

  it('ends once, even when lostpointercapture follows pointerup', () => {
    const { el, log } = setup();
    el.dispatchEvent(pe('pointerup', 1));
    el.dispatchEvent(pe('lostpointercapture', 1));
    expect(log).toEqual(['end:pointerup']);
  });

  it('ends on lost capture without a pointerup (the stuck-to-cursor bug)', () => {
    const { el, log } = setup();
    el.dispatchEvent(pe('lostpointercapture', 1));
    el.dispatchEvent(pe('pointermove', 1));
    expect(log).toEqual(['cancel:lostpointercapture']);
  });

  it('ignores lostpointercapture bubbling from a child', () => {
    const { el, log } = setup();
    const child = new EventTarget();
    // Emulate bubbling: the event's target is the child, delivered at el.
    const e = pe('lostpointercapture', 1);
    Object.defineProperty(e, 'target', { value: child });
    el.dispatchEvent(e);
    expect(log).toEqual([]);
  });

  it('ends on pointercancel and on window blur', () => {
    const a = setup();
    a.el.dispatchEvent(pe('pointercancel', 1));
    expect(a.log).toEqual(['cancel:pointercancel']);
    const b = setup();
    b.win.dispatchEvent(new Event('blur'));
    b.el.dispatchEvent(pe('pointermove', 1));
    expect(b.log).toEqual(['cancel:blur']);
  });

  it('ends when the mouse moves with no button held (release we never heard about)', () => {
    const { el, log } = setup();
    el.dispatchEvent(pe('pointermove', 1, { buttons: 0 }));
    el.dispatchEvent(pe('pointermove', 1));
    expect(log).toEqual(['end:pointermove']);
  });

  it('keeps several fingers apart, so several faders move at once', () => {
    const el = new FakeEl();
    const win = new EventTarget();
    const log: string[] = [];
    for (const id of [11, 12]) startDrag(el, pe('pointerdown', id, { pointerType: 'touch' }), {
      move: (e) => log.push(`move${e.pointerId}`), end: (e) => log.push(`end${e?.pointerId}`),
    }, win);
    el.dispatchEvent(pe('pointermove', 11, { pointerType: 'touch', buttons: 0 }));
    el.dispatchEvent(pe('pointermove', 12, { pointerType: 'touch' }));
    el.dispatchEvent(pe('pointerup', 11, { pointerType: 'touch' }));
    el.dispatchEvent(pe('pointermove', 12, { pointerType: 'touch' }));
    el.dispatchEvent(pe('pointerup', 12, { pointerType: 'touch' }));
    // touch moves with buttons 0 do not end the drag (only mouse does)
    expect(log).toEqual(['move11', 'move12', 'end11', 'move12', 'end12']);
  });

  it('a release away from the last move moves there first (fast flick)', () => {
    const { el, log } = setup();
    el.dispatchEvent(pe('pointermove', 1, { x: 5 }));
    el.dispatchEvent(pe('pointerup', 1, { x: 300, y: 200 }));
    expect(log).toEqual(['move', 'move', 'end:pointerup']);
  });

  it('a no-button mouse move far away also lands there before ending', () => {
    const { el, log } = setup();
    el.dispatchEvent(pe('pointermove', 1, { buttons: 0, x: 300 }));
    expect(log).toEqual(['move', 'end:pointermove']);
  });

  it('lost capture with the mouse button already up is a release there', () => {
    const { el, log } = setup();
    el.dispatchEvent(pe('lostpointercapture', 1, { buttons: 0, x: 300 }));
    expect(log).toEqual(['move', 'end:lostpointercapture']);
  });

  it('a cancel does not move to where the pointer went', () => {
    const { el, log } = setup();
    el.dispatchEvent(pe('pointercancel', 1, { x: 300 }));
    expect(log).toEqual(['cancel:pointercancel']);
  });

  it('stop() ends silently', () => {
    const { el, log, d } = setup();
    d.stop();
    el.dispatchEvent(pe('pointerup', 1));
    expect(log).toEqual([]);
  });
});
