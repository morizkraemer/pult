// The screen Pult runs on: browser-gesture guards, wake lock, fullscreen and
// what the device can do. A FOH touchscreen must never zoom, scroll the page,
// open a long-press menu or go to sleep mid-show.

class Device {
  /** Touch points the screen reports (0 = no touch). */
  touchPoints = $state(0);
  /** A finger (coarse pointer) is available. */
  touch = $state(false);
  /** Wake lock and other APIs need a secure context (https or localhost). */
  secure = $state(false);
  wakeLock = $state<'held' | 'released' | 'unsupported' | 'insecure' | 'failed'>('released');
  fullscreen = $state(false);
  /** Last WebSocket round trip, ms. */
  rtt = $state<number | null>(null);

  private lock: WakeLockSentinel | null = null;

  install() {
    this.touchPoints = navigator.maxTouchPoints ?? 0;
    this.touch = matchMedia('(any-pointer: coarse)').matches;
    this.secure = window.isSecureContext;
    this.fullscreen = !!document.fullscreenElement;

    // Long press opens the browser's context menu; text fields keep theirs.
    window.addEventListener('contextmenu', (e) => { if (!isText(e.target)) e.preventDefault(); });
    // Safari's pinch events ignore touch-action and the viewport tag.
    for (const t of ['gesturestart', 'gesturechange', 'gestureend']) {
      document.addEventListener(t, (e) => e.preventDefault(), { passive: false });
    }
    // Nothing on the page is draggable.
    window.addEventListener('dragstart', (e) => e.preventDefault());
    // Safari only shows :active styles when the page listens for touches.
    document.addEventListener('touchstart', () => {}, { passive: true });

    // Wake lock needs a user gesture on some browsers and is dropped
    // whenever the page is hidden, so ask on the first press and on return.
    window.addEventListener('pointerdown', () => this.keepAwake(), { once: true });
    document.addEventListener('visibilitychange', () => { if (document.visibilityState === 'visible') this.keepAwake(); });
    document.addEventListener('fullscreenchange', () => (this.fullscreen = !!document.fullscreenElement));
  }

  async keepAwake() {
    if (!this.secure) { this.wakeLock = 'insecure'; return; }
    if (!('wakeLock' in navigator)) { this.wakeLock = 'unsupported'; return; }
    if (this.lock && !this.lock.released) return;
    try {
      this.lock = await navigator.wakeLock.request('screen');
      this.wakeLock = 'held';
      this.lock.addEventListener('release', () => (this.wakeLock = 'released'));
    } catch {
      this.wakeLock = 'failed';
    }
  }

  async toggleFullscreen() {
    try {
      if (document.fullscreenElement) await document.exitFullscreen();
      else await document.documentElement.requestFullscreen({ navigationUI: 'hide' });
    } catch { /* not allowed here (iPhone, some iPads): use Add to Home Screen */ }
  }

  get canFullscreen() { return !!document.documentElement.requestFullscreen; }
}

function isText(t: EventTarget | null) {
  const el = t as HTMLElement | null;
  return !!el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.isContentEditable);
}

export const device = new Device();
