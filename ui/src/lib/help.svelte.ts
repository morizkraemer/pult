// Shared state of the Help viewer (window, pop-up and Menu page): which
// chapter and heading is open, back/forward history and the search, as in
// MA3's help (Topics and Search tabs, ◀ ▶ in the title bar).

import { CHAPTERS } from './manual';

export interface Place { file: string; id?: string }

class Help {
  place = $state<Place>({ file: 'README.md' });
  tab = $state<'topics' | 'search'>('topics');
  query = $state('');
  zoom = $state(1);
  back = $state<Place[]>([]);
  fwd = $state<Place[]>([]);

  /** Opens a chapter (and heading); a link like "07-cues.md#mib" works too. */
  go(to: Place | string) {
    const p = typeof to === 'string' ? parseLink(to, this.place.file) : to;
    if (!p || !CHAPTERS.some((c) => c.file === p.file)) return;
    if (p.file === this.place.file && p.id === this.place.id) return;
    this.back = [...this.back.slice(-49), this.place];
    this.fwd = [];
    this.place = p;
  }
  goBack() {
    const p = this.back.at(-1);
    if (!p) return;
    this.fwd = [this.place, ...this.fwd];
    this.back = this.back.slice(0, -1);
    this.place = p;
  }
  goFwd() {
    const p = this.fwd[0];
    if (!p) return;
    this.back = [...this.back, this.place];
    this.fwd = this.fwd.slice(1);
    this.place = p;
  }
  /** MA3 `Help Store`: the search tab with that word. */
  find(q: string) {
    this.query = q;
    this.tab = 'search';
  }
}

export function parseLink(href: string, from: string): Place | null {
  if (/^[a-z]+:/i.test(href)) return null;
  const [path, id] = href.split('#');
  const file = path ? path.split('/').pop()! : from;
  if (!file.endsWith('.md')) return null;
  return { file, ...(id ? { id } : {}) };
}

export const help = new Help();
