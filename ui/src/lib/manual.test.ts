import { describe, expect, it } from 'vitest';
import { CHAPTERS, SECTIONS, TITLES, isCommand, render, search, slug } from './manual';
import { parseLink } from './help.svelte';
import { parse, plan } from './commandline';

describe('manual', () => {
  it('loads every chapter, contents first', () => {
    expect(CHAPTERS[0].file).toBe('README.md');
    expect(CHAPTERS.length).toBeGreaterThanOrEqual(13);
    expect(TITLES['07-cues-and-sequences.md']).toBe('7. Cues and sequences');
  });

  it('makes GitHub heading ids', () => {
    expect(slug('Split in/out fade (MA3 0/5)')).toBe('split-inout-fade-ma3-05');
    expect(slug('Speed masters 3.1 - 3.16')).toBe('speed-masters-31---316');
    expect(slug('Off, off fade and Fix')).toBe('off-off-fade-and-fix');
  });

  it('every link between chapters points at a heading that exists', () => {
    const ids = new Map(CHAPTERS.map((c) => [c.file, new Set(c.headings.map((h) => h.id))]));
    for (const c of CHAPTERS) {
      for (const m of c.html.matchAll(/data-link="([^"]+)"/g)) {
        const p = parseLink(m[1], c.file);
        if (!p || p.file === 'BUGS.md') continue;
        expect(ids.has(p.file), `${c.file} → ${m[1]}`).toBe(true);
        if (p.id) expect(ids.get(p.file)!.has(p.id), `${c.file} → ${m[1]}`).toBe(true);
      }
    }
  });

  it('renders tables, lists, code and quotes', () => {
    const c = render('x.md', '# T\n\n| a | b |\n|---|---|\n| `Store Cue 3` | **x** |\n\n- one\n  more\n- two\n\n> note\n\n```\nGroup 2  (comment)\n```\n');
    expect(c.html).toContain('<table>');
    expect(c.html).toContain('<code data-cmd="Store Cue 3">');
    expect(c.html).toContain('<li>one more</li>');
    expect(c.html).toContain('<blockquote>');
    expect(c.html).toContain('<code data-cmd="Group 2">Group 2</code>  (comment)');
  });

  it('only real command lines are tappable', () => {
    expect(isCommand('Store Cue 5 /merge')).toBe(true);
    expect(isCommand('Cue 3 CueFade 0/5')).toBe(true);
    expect(isCommand('./dev.sh --hot')).toBe(false);
    expect(isCommand('--fresh')).toBe(false);
    expect(isCommand('/remove')).toBe(false);
    expect(isCommand('Assign Sequence <n> At Executor <n>')).toBe(false);
  });

  it('search finds sections, titles first', () => {
    const hits = search(SECTIONS, TITLES, 'move in black');
    expect(hits[0].section.title).toMatch(/MIB/);
    expect(search(SECTIONS, TITLES, 'zzzqqq')).toEqual([]);
  });

  it('Help on the command line opens the manual with a search', () => {
    expect(parse('Help').help).toBe('');
    expect(parse('Help Store').help).toBe('Store');
    expect(plan(parse('help "off fade"'), { show: { fixtures: [], groups: [], presets: [], sequences: [], executors: [], fixture_types: [] } as never, selection: [], page: 1, selectedExecutor: null, presetKind: 'dimmer' }).help).toEqual({ query: 'off fade' });
  });
});
