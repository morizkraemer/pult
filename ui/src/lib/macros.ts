// Macros (board "11 Macros"): numbered lists of command lines, kept in the
// show's ui map as `macros`. "Wait 2" pauses for two seconds.

export interface Macro { id: number; name: string; lines: string[]; /** MA3 Appearance. */ appearance?: number }

export function readMacros(ui: Record<string, unknown> | undefined): Macro[] {
  const raw = ui?.macros;
  if (!Array.isArray(raw)) return [];
  return raw.flatMap((m): Macro[] => (m && typeof m === 'object' && typeof (m as Macro).id === 'number'
    ? [{ id: (m as Macro).id, name: String((m as Macro).name ?? ''), lines: Array.isArray((m as Macro).lines) ? (m as Macro).lines.map(String) : [], ...(typeof (m as Macro).appearance === 'number' ? { appearance: (m as Macro).appearance } : {}) }]
    : [])).sort((a, b) => a.id - b.id);
}

/** Seconds of a "Wait n" line, else null. */
export function waitSeconds(line: string): number | null {
  const m = /^\s*wait\s+(\d+(?:\.\d+)?)\s*$/i.exec(line);
  return m ? Math.min(600, parseFloat(m[1])) : null;
}

export function putMacro(list: Macro[], m: Macro): Macro[] {
  return list.some((x) => x.id === m.id) ? list.map((x) => (x.id === m.id ? m : x)) : [...list, m].sort((a, b) => a.id - b.id);
}
