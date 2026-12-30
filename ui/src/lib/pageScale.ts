// Scale of this screen (Configure display): the whole page drawn bigger or
// smaller, so it has less or more room. A page can't zoom itself on a desktop
// browser; the Pult app (desktop/scale.js) and tablets (viewport tag) can.

interface PultApp { scale(percent: number): void }
const app = () => (window as unknown as { pultApp?: PultApp }).pultApp;

/** iPads report themselves as Macs, with touch. */
const tablet = () => /iPad|iPhone|Android/.test(navigator.userAgent) || (/Macintosh/.test(navigator.userAgent) && navigator.maxTouchPoints > 1);

/** Whether the Scale setting does anything here. */
export const canScale = () => !!app() || tablet();

/** The viewport tag for a scale. Without a width, the page gets the device's width / scale. */
export function viewportTag(percent: number): string {
  const s = percent / 100;
  return percent === 100
    ? 'width=device-width, initial-scale=1, maximum-scale=1, user-scalable=no, viewport-fit=cover'
    : `initial-scale=${s}, minimum-scale=${s}, maximum-scale=${s}, user-scalable=no, viewport-fit=cover`;
}

export function applyPageScale(percent: number) {
  if (app()) return app()!.scale(percent);
  if (tablet()) document.querySelector('meta[name=viewport]')?.setAttribute('content', viewportTag(percent));
}
