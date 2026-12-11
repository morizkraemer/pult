// The user manual (docs/manual/*.md in the repo), built into the UI so the
// Help window can show and search it offline. Markdown stays the source; this
// renders the small subset the manual uses (headings, paragraphs, lists,
// tables, code, quotes, links, bold, italic) and splits it into sections for
// search. MA3 has the manual built into the console the same way (Help).

export interface Heading { level: number; text: string; id: string }
export interface Section { chapter: string; id: string; title: string; text: string }
export interface Chapter { file: string; title: string; html: string; headings: Heading[] }

/** GitHub's heading ids, so links written for GitHub work here too. */
export function slug(text: string): string {
  return text.toLowerCase().trim()
    .replace(/[^\p{L}\p{N}\s_-]/gu, '')
    .replace(/\s/g, '-');
}

import { parse } from './commandline';

/** Text the command line takes (Store Cue 3, Group 2 At 50): tappable in the manual. */
export function isCommand(text: string): boolean {
  const t = text.trim();
  if (!t || /^[./-]|--|\.md|\.sh|^\/|<[a-z]|…/.test(t) || /^\d+(\.\d+)?$/.test(t)) return false;
  try { const p = parse(t); return !!(p.verb || p.objects.length || p.at || p.cueFade || p.grid || p.phaserStep || p.storeDefault); } catch { return false; }
}
const cmdAttr = (code: string) => (isCommand(code) ? ` data-cmd="${esc(code)}"` : '');

const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

/** Plain text of inline markdown (for headings, ids and search). */
export function plain(s: string): string {
  return s.replace(/`([^`]*)`/g, '$1').replace(/\[([^\]]*)\]\([^)]*\)/g, '$1').replace(/\*\*([^*]+)\*\*/g, '$1').replace(/\*([^*]+)\*/g, '$1');
}

/** Inline markdown to HTML. Code spans become tappable (they go to the command line). */
export function inline(s: string): string {
  const parts = s.split(/(`[^`]*`)/g);
  return parts.map((p) => {
    if (p.startsWith('`') && p.endsWith('`') && p.length > 1) {
      const code = p.slice(1, -1);
      return `<code${cmdAttr(code)}>${esc(code)}</code>`;
    }
    let h = esc(p);
    h = h.replace(/\[([^\]]+)\]\(([^)\s]+)\)/g, (_, t, href) => `<a href="${href}" data-link="${href}">${t}</a>`);
    h = h.replace(/&lt;(https?:\/\/[^\s&]+)&gt;/g, (_, u) => `<a href="${u}" data-link="${u}">${u}</a>`);
    h = h.replace(/\*\*([^*]+)\*\*/g, '<b>$1</b>').replace(/(^|[^*\w])\*([^*\s][^*]*)\*/g, '$1<i>$2</i>');
    return h;
  }).join('');
}

const cells = (row: string) => row.trim().replace(/^\|/, '').replace(/\|$/, '').split(/(?<!\\)\|/).map((c) => c.trim().replace(/\\\|/g, '|'));

/** Renders one chapter. */
export function render(file: string, md: string): Chapter {
  const lines = md.replace(/\r/g, '').split('\n');
  const out: string[] = [];
  const headings: Heading[] = [];
  const used = new Map<string, number>();
  let title = file;
  let i = 0;
  const isBlockStart = (l: string) => /^(#{1,6}\s|```|>|\||\s*[-*]\s|\s*\d+\.\s)/.test(l) || !l.trim();
  while (i < lines.length) {
    const l = lines[i];
    if (!l.trim()) { i++; continue; }
    let m = /^(#{1,6})\s+(.*)$/.exec(l);
    if (m) {
      const level = m[1].length, text = plain(m[2]);
      let id = slug(text);
      const n = used.get(id) ?? 0;
      used.set(id, n + 1);
      if (n) id = `${id}-${n}`;
      if (level === 1) title = text;
      headings.push({ level, text, id });
      out.push(`<h${level} id="${id}">${inline(m[2])}</h${level}>`);
      i++; continue;
    }
    if (l.startsWith('```')) {
      const body: string[] = [];
      i++;
      while (i < lines.length && !lines[i].startsWith('```')) body.push(lines[i++]);
      i++;
      out.push(`<pre>${body.map((b) => {
        // A command line in a code block is tappable; its comment is not.
        const [cmd, ...rest] = b.split(/(\s{2,}.*)$/);
        return cmd.trim() ? `<code${cmdAttr(cmd.trim())}>${esc(cmd)}</code>${esc(rest.join(''))}` : esc(b);
      }).join('\n')}</pre>`);
      continue;
    }
    if (l.startsWith('>')) {
      const body: string[] = [];
      while (i < lines.length && lines[i].startsWith('>')) body.push(lines[i++].replace(/^>\s?/, ''));
      out.push(`<blockquote>${render(file, body.join('\n')).html}</blockquote>`);
      continue;
    }
    if (l.startsWith('|')) {
      const rows: string[] = [];
      while (i < lines.length && lines[i].startsWith('|')) rows.push(lines[i++]);
      const head = cells(rows[0]);
      const body = rows.slice(/^\|[\s:|-]+\|?$/.test(rows[1] ?? '') ? 2 : 1).map(cells);
      out.push(`<div class="tw"><table><thead><tr>${head.map((c) => `<th>${inline(c)}</th>`).join('')}</tr></thead><tbody>${
        body.map((r) => `<tr>${r.map((c) => `<td>${inline(c)}</td>`).join('')}</tr>`).join('')}</tbody></table></div>`);
      continue;
    }
    m = /^(\s*)([-*]|\d+\.)\s+(.*)$/.exec(l);
    if (m) {
      const ordered = /\d/.test(m[2]);
      const items: string[] = [];
      while (i < lines.length) {
        const li = /^(\s*)([-*]|\d+\.)\s+(.*)$/.exec(lines[i]);
        if (li && li[1].length === m[1].length) { items.push(li[3]); i++; continue; }
        // Continuation lines (indented, not a new block) join the item.
        if (items.length && lines[i].trim() && /^\s+/.test(lines[i]) && !li) { items[items.length - 1] += ' ' + lines[i].trim(); i++; continue; }
        break;
      }
      const tag = ordered ? 'ol' : 'ul';
      out.push(`<${tag}>${items.map((t) => `<li>${inline(t)}</li>`).join('')}</${tag}>`);
      continue;
    }
    const para: string[] = [];
    while (i < lines.length && lines[i].trim() && !(para.length && isBlockStart(lines[i]))) para.push(lines[i++].trim());
    out.push(`<p>${inline(para.join(' '))}</p>`);
  }
  return { file, title, html: out.join('\n'), headings };
}

/** Sections (text under each heading) for search. */
export function sections(file: string, md: string): Section[] {
  const out: Section[] = [];
  let cur: Section | null = null;
  const used = new Map<string, number>();
  let inCode = false;
  for (const l of md.split('\n')) {
    if (l.startsWith('```')) inCode = !inCode;
    const m = !inCode ? /^(#{1,6})\s+(.*)$/.exec(l) : null;
    if (m) {
      const title = plain(m[2]);
      let id = slug(title);
      const n = used.get(id) ?? 0;
      used.set(id, n + 1);
      if (n) id = `${id}-${n}`;
      cur = { chapter: file, id, title, text: '' };
      out.push(cur);
    } else if (cur) cur.text += ' ' + plain(l.replace(/^[>|#\s-]+|\|/g, ' '));
  }
  for (const s of out) s.text = s.text.replace(/\s+/g, ' ').trim();
  return out;
}

export interface Hit { section: Section; chapterTitle: string; score: number; snippet: string }

/** Every word must appear (title or text); title hits and keyword-like hits rank first. */
export function search(all: Section[], titles: Record<string, string>, query: string, max = 40): Hit[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return [];
  const hits: Hit[] = [];
  for (const s of all) {
    const t = s.title.toLowerCase(), x = s.text.toLowerCase();
    if (!words.every((w) => t.includes(w) || x.includes(w))) continue;
    let score = 0;
    for (const w of words) {
      if (t.includes(w)) score += 10;
      score += Math.min(5, x.split(w).length - 1);
    }
    if (t.includes(query.toLowerCase())) score += 20;
    const at = x.indexOf(words[0]);
    const from = Math.max(0, at - 50);
    const snippet = (from ? '…' : '') + s.text.slice(from, from + 160) + (s.text.length > from + 160 ? '…' : '');
    hits.push({ section: s, chapterTitle: titles[s.chapter] ?? s.chapter, score, snippet });
  }
  return hits.sort((a, b) => b.score - a.score).slice(0, max);
}

// ---------------------------------------------------------------- content ----

const RAW = import.meta.glob('../../../docs/manual/*.md', { query: '?raw', import: 'default', eager: true }) as Record<string, string>;

const name = (path: string) => path.split('/').pop()!;
const FILES = Object.keys(RAW).sort();

/** Chapters in order; README (the contents page) first. */
export const CHAPTERS: Chapter[] = FILES.map((p) => render(name(p), RAW[p]))
  .sort((a, b) => (a.file === 'README.md' ? -1 : b.file === 'README.md' ? 1 : a.file.localeCompare(b.file)));
export const SECTIONS: Section[] = FILES.flatMap((p) => sections(name(p), RAW[p]));
export const TITLES: Record<string, string> = Object.fromEntries(CHAPTERS.map((c) => [c.file, c.title]));
