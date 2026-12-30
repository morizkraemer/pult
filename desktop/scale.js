// Menu > Configure display > Scale: draws one window bigger or smaller, so the
// page has less or more room. Not setZoomFactor: Chromium keeps that per
// address, so every Pult window would follow. Mouse and touch keep window
// coordinates, Chromium converts them.
function applyScale(w, displayFactor) {
  if (w.isDestroyed()) return;
  const wc = w.webContents, s = (w.pultScale ?? 100) / 100;
  if (s === 1) { if (w.pultScaled) wc.disableDeviceEmulation(); w.pultScaled = false; return; }
  const [width, height] = w.getContentSize();
  if (!width || !height) return;
  w.pultScaled = true;
  wc.enableDeviceEmulation({
    screenPosition: 'desktop', screenSize: { width, height }, viewPosition: { x: 0, y: 0 },
    deviceScaleFactor: displayFactor * s,
    viewSize: { width: Math.ceil(width / s), height: Math.ceil(height / s) }, scale: s,
  });
}
/** Percent from a page, or null when it isn't one of the page's sizes. */
const readScale = (n) => (Number.isFinite(n) && n >= 50 && n <= 150 ? Math.round(n) : null);
module.exports = { applyScale, readScale };
