// Screen-side state: the command line, the selected executor.
// None of this is in the engine; a reload starts fresh and the show keeps going.

import { engine } from './engine.svelte';
import { screens } from './screen.svelte';
import { parse, plan, tokenize, type Context } from './commandline';
import { FEATURE_GROUPS, type FeatureGroup } from './attributes';
import type { PresetKind } from './types';
import { phaserEdit } from './phaserEdit.svelte';
import { patchDraft } from './patchDraft.svelte';

class Ui {
  line = $state('');
  /** Last result: what ran, or what went wrong. */
  echo = $state<{ text: string; error: boolean }>({ text: '', error: false });
  history = $state<string[]>([]);
  selectedExecutor = $state<number | null>(null);
  /** Encoder bar layer: attribute values, or the edited phaser's settings. */
  encoderLayer = $state<'absolute' | 'phaser'>('absolute');
  #featureGroup = $state.raw<FeatureGroup>(FEATURE_GROUPS[0]);
  /** Preset pool shown in Program; follows the feature group, as on MA3. */
  presetPool = $state<PresetKind | 'phaser'>(FEATURE_GROUPS[0].kind);

  get featureGroup() { return this.#featureGroup; }
  /** Feature group step from a controller key (wraps). */
  stepFeatureGroup(dir: number) {
    const i = FEATURE_GROUPS.indexOf(this.#featureGroup);
    this.featureGroup = FEATURE_GROUPS[(i + dir + FEATURE_GROUPS.length) % FEATURE_GROUPS.length];
  }
  set featureGroup(g: FeatureGroup) { this.#featureGroup = g; this.presetPool = g.kind; phaserEdit.featureGroup = g; }

  context(): Context | null {
    const show = engine.show, st = engine.snap?.state;
    if (!show) return null;
    return {
      show,
      selection: st?.programmer.selection ?? [],
      page: st?.page ?? 1,
      selectedExecutor: this.selectedExecutor,
      presetKind: this.featureGroup.kind,
    };
  }

  /** Runs a command line now. Returns true when it ran without error. */
  async run(text = this.line): Promise<boolean> {
    text = text.trim();
    if (!text) return false;
    const ctx = this.context();
    if (!ctx) { this.fail('not connected to the engine'); return false; }
    let p;
    try {
      p = plan(parse(text), ctx);
    } catch (e) {
      this.fail((e as Error).message);
      return false;
    }
    try {
      for (const c of p.commands) await engine.send(c);
      if (p.view) screens.act(p.view);
      if (p.selectExecutor !== undefined) this.selectedExecutor = p.selectExecutor;
      if (p.editPhaser !== undefined) {
        // MA3: Edit Phaser opens it in the Phaser layer; the editor window,
        // where placed, follows it.
        phaserEdit.choose(p.editPhaser);
        this.encoderLayer = 'phaser';
      }
      this.history = [text, ...this.history.slice(0, 49)];
      this.echo = { text, error: false };
      if (p.patch) {
        const n = patchDraft.stagePatch(p.patch.fixtures, p.patch.address);
        this.echo = { text: `${n} change${n === 1 ? '' : 's'} staged: Apply in Patch`, error: false };
      }
      this.line = '';
      return true;
    } catch (e) {
      this.fail((e as Error).message);
      return false;
    }
  }

  private fail(msg: string) {
    this.echo = { text: msg, error: true };
  }

  /** Appends a word from a key, keeping one space between words. */
  type(word: string) {
    const glue = /^[\d.]$/.test(word) && /[\d.]$/.test(this.line) ? '' : ' ';
    this.line = (this.line ? this.line + glue : '') + word;
  }

  /** Removes the last word (Oops on a non-empty line). */
  backspace() {
    const toks = tokenize(this.line);
    toks.pop();
    this.line = toks.map((t) => (t.startsWith('"') ? `${t}"` : t)).join(' ');
  }

  /**
   * A pool tile or executor was tapped. With an empty line it does the
   * tile's default action; otherwise the object completes the command
   * (Store Group 5, Delete Preset 3 …) and runs, as on MA3.
   */
  async object(words: string, fallback?: () => void) {
    if (!this.line.trim()) {
      if (fallback) fallback();
      else await this.run(words);
      return;
    }
    this.type(words);
    const verb = tokenize(this.line)[0]?.toLowerCase() ?? '';
    const waitForMore = verb.startsWith('lab') || (verb.startsWith('ass') && !/exec|exe|ex|\be\b/i.test(words));
    if (!waitForMore) await this.run();
  }
}

export const ui = new Ui();
