// 3D window: a gobo picture as the light mask the drawing takes. On the page,
// because only there every kind of picture (SVG too) can be read.
import { GOBO_SIZE as N } from './draw';

/** 255 = light gets through. Null when the picture can't be read. */
export async function goboPixels(url: string): Promise<Uint8Array | null> {
  const img = new Image();
  img.src = url;
  try { await img.decode(); } catch { return null; }
  const c = document.createElement('canvas');
  c.width = c.height = N;
  const g = c.getContext('2d', { willReadFrequently: true })!;
  const W = img.naturalWidth || N, H = img.naturalHeight || N;
  const over = (back: string) => {
    g.fillStyle = back; g.fillRect(0, 0, N, N);
    const size = Math.max(W, H), k = N / size;
    g.drawImage(img, ((size - W) / 2) * k, ((size - H) / 2) * k, W * k, H * k);
    const p = g.getImageData(0, 0, N, N).data, out = new Uint8Array(N * N);
    for (let i = 0; i < out.length; i++) out[i] = Math.max(p[i * 4], p[i * 4 + 1], p[i * 4 + 2]);
    return out;
  };
  // Usually black metal, see-through where the light goes. White on see-through is the other way round.
  let mask = over('#fff');
  if (!mask.some((v) => v < 100)) mask = over('#000');
  return disc(mask);
}

/** Cuts the gobo's round metal out of its square picture, so nothing shines past its rim. */
export function disc(mask: Uint8Array): Uint8Array {
  const n = Math.sqrt(mask.length), out = new Uint8Array(mask.length);
  let x0 = 0, y0 = 0, w = n;
  // Light corners: the picture shows more than the metal. Its dark part says where that is.
  if ([0, n - 1, n * (n - 1), n * n - 1].every((i) => mask[i] > 150)) {
    let a = n, b = 0, c = n, d = 0;
    mask.forEach((v, i) => { if (v < 100) { const x = i % n, y = (i - x) / n; a = Math.min(a, x); b = Math.max(b, x + 1); c = Math.min(c, y); d = Math.max(d, y + 1); } });
    // Only when it is a round plate, not some dark lines in the light.
    if (b - a > n * 0.6 && Math.abs(b - a - (d - c)) < n * 0.05) { x0 = a; y0 = c; w = Math.max(b - a, d - c); }
  }
  for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) {
    if (Math.hypot(x + 0.5 - n / 2, y + 0.5 - n / 2) > n * 0.475) continue;
    out[y * n + x] = mask[Math.min(n - 1, Math.floor(y0 + (y + 0.5) * w / n)) * n + Math.min(n - 1, Math.floor(x0 + (x + 0.5) * w / n))];
  }
  return out;
}
