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
