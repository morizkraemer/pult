// Layout encoder bar (MA3 Layout Encoder Bar, Position function): while a
// Layout view is in Setup with elements picked, the encoder bar turns into
// Pos X, Pos Y, Width, Height, Scale, Rotate for those elements. The Layout
// view fills this in; the encoder bar only draws it.

export interface LayoutEnc { id: string; name: string; fn: string; text: string; nudge: (d: number) => void }

class LayoutEncState {
  /** Title for the hint ("Layout 1 · 3 elements"); null = encoder bar as usual. */
  title = $state<string | null>(null);
  encs = $state<LayoutEnc[]>([]);
  clear() { this.title = null; this.encs = []; }
}
export const layoutEnc = new LayoutEncState();
