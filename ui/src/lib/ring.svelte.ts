// PROTOTYPE (controller ring proposal, not wired to the engine yet):
// a box of button executors that a controller's pads currently play,
// like Ableton's session ring. One ring per device. The real thing would
// live in show.input per device and come from the engine snapshot.

export type Ring = {
  device: string;
  /** Short tag drawn on the box (2-3 characters). */
  tag: string;
  /** Top left executor of the box. */
  origin: number;
  cols: number;
  rows: number;
  color: string;
};

export const ring = $state<{ rings: Ring[]; grid: number }>({
  rings: [{ device: 'Traktor Kontrol F1', tag: 'F1', origin: 111, cols: 4, rows: 4, color: '#ff4a3d' }],
  // Button grid width: every Button executors window lays slots out this wide.
  grid: 8,
});

if (typeof window !== 'undefined') (window as unknown as { __ring: typeof ring }).__ring = ring;

/** Row and column of a slot on the button grid. */
export function cell(slot: number, first: number, grid: number): { r: number; c: number } {
  const i = slot - first;
  return { r: Math.floor(i / grid), c: ((i % grid) + grid) % grid };
}
