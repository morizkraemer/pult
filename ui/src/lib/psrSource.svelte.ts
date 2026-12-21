// The show file the Partial show read page reads from (MA3 PSR: pick a
// show, then pick its objects). Set by Menu > Backup (Import on a Shows row,
// or Import from file), read by views/PartialShowRead.svelte.
import { engine } from './engine.svelte';
import { screens } from './screen.svelte';
import type { Scan } from './psr';

class PsrSource {
  /** The other show's file text, sent again with the read. */
  file = $state('');
  /** "BHF v0012" or the file's name. */
  label = $state('');
  scan = $state<Scan | null>(null);

  /** Scans `file` and opens the page; throws when it is not a show file. */
  async open(file: string, label: string) {
    const scan = (await engine.send({ cmd: 'scan_show', file } as never)) as Scan;
    this.file = file;
    this.label = label;
    this.scan = scan;
    screens.menu = 'psr';
  }

  /** Scans again after a read: what is the same here has changed. */
  async rescan() {
    if (this.file) this.scan = (await engine.send({ cmd: 'scan_show', file: this.file } as never)) as Scan;
  }

  close() {
    this.file = '';
    this.scan = null;
    screens.menu = 'backup';
  }
}

export const psrSource = new PsrSource();
