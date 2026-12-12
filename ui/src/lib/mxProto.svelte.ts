// Prototype state for the MA3 MAtricks window and pool (UI only, not sent
// to the engine yet; thread "Bring MAtricks up to MA3").
import { NO_MX, type Mx } from './mx';

export interface StoredMx { id: number; name: string; mx: Mx }

const seed = (): Mx => structuredClone(NO_MX);

class MxProto {
  mx = $state<Mx>(seed());
  /** Which pool object the current MAtricks came from (lit in the pool). */
  from = $state<number | null>(null);
  pool = $state<StoredMx[]>([]);
  reset() { this.mx = seed(); this.from = null; }
  store(id: number, name?: string) {
    const old = this.pool.find((p) => p.id === id);
    const e = { id, name: name ?? old?.name ?? `MAtricks ${id}`, mx: $state.snapshot(this.mx) as Mx };
    this.pool = [...this.pool.filter((p) => p.id !== id), e].sort((a, b) => a.id - b.id);
    this.from = id;
  }
  call(id: number) { const p = this.pool.find((x) => x.id === id); if (p) { this.mx = structuredClone($state.snapshot(p.mx) as Mx); this.from = id; } }
}

export const mxp = new MxProto();
if (typeof window !== 'undefined') (window as any).__mxp = mxp;

/** What a MAtricks window shows (MA3 title bar Grid / Layers / Shuffle, left toolbar X / Y / Z), per window. */
export interface MxView { grid: boolean; layers: boolean; shuffle: boolean; x: boolean; y: boolean; z: boolean }
class MxViews {
  all = $state<Record<string, MxView>>({});
  of(id: string): MxView { return this.all[id] ?? { grid: true, layers: true, shuffle: true, x: true, y: true, z: false }; }
  set(id: string, p: Partial<MxView>) { this.all[id] = { ...this.of(id), ...p }; }
}
export const mxViews = new MxViews();
if (typeof window !== 'undefined') (window as any).__mxv = mxViews;
