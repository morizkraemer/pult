// Macros (board "11 Macros"): numbered lists of command lines, kept in the
// show's ui map as `macros`. "Wait 2" pauses for two seconds.

/** One line. `execute` off (MA3 Execute = No): it is only typed on the command
 * line, for the user to finish or press Please. */
export interface MacroLine { cmd: string; execute: boolean }

export interface Macro { id: number; name: string; lines: MacroLine[]; /** MA3 Appearance. */ appearance?: number }

/** Shows from before Execute keep lines as plain strings: those run. */
function readLine(l: unknown): MacroLine {
  if (l && typeof l === 'object') return { cmd: String((l as MacroLine).cmd ?? ''), execute: (l as MacroLine).execute !== false };
  return { cmd: String(l), execute: true };
}

export function readMacros(ui: Record<string, unknown> | undefined): Macro[] {
  const raw = ui?.macros;
  if (!Array.isArray(raw)) return [];
  return raw.flatMap((m): Macro[] => (m && typeof m === 'object' && typeof (m as Macro).id === 'number'
    ? [{ id: (m as Macro).id, name: String((m as Macro).name ?? ''), lines: Array.isArray((m as Macro).lines) ? (m as Macro).lines.map(readLine) : [], ...(typeof (m as Macro).appearance === 'number' ? { appearance: (m as Macro).appearance } : {}) }]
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
