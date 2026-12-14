// Keeps the hardware bindings in step with the surfaces (Menu > Controllers):
// when a show is loaded (or changed on another screen) and a surface's
// bindings in the engine differ from what the surface says, they are
// written again (input_surface). Old shows come out of the engine's
// executor migration with their controller drawings but without the
// executor bindings, and get them here. Screens with Full rights only.
import { engine } from './engine.svelte';
import { bindingsFor, controlKey, readControllers } from './controllers';
import { rights } from './rights.svelte';
import type { Binding } from './types';

const sig = (bs: Binding[]) => bs.map((b) => `${controlKey(b.device, b.control)}>${JSON.stringify(b.target)}>${b.mode ?? ''}`).sort().join('\n');
let sent = new Map<string, string>();

export function syncSurfaces() {
  $effect(() => {
    const show = engine.show;
    if (!show || !rights.canProgram) return;
    const have = show.input?.bindings ?? [];
    for (const c of readControllers(show)) {
      const want = bindingsFor(c);
      const s = sig(want);
      if (s === sig(have.filter((b) => b.surface === c.id)) || sent.get(c.id) === s) continue;
      sent.set(c.id, s);
      engine.send({ cmd: 'input_surface', surface: c.id, bindings: want }).catch((e) => { sent.delete(c.id); console.warn('input_surface', e.message); });
    }
  });
}
export const resetSurfaceSync = () => (sent = new Map());
