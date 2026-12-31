// The PC keyboard as a picture (Menu > Keyboard shortcuts): rows of keys, 15
// key widths each, by the browser's key codes. What is printed on a key
// depends on the keyboard; a web page can't ask, so it is guessed from the
// language and corrected by the first key press that disagrees.

export type Cap = { code: string; w: number; /** Can't be a shortcut. */ fixed?: string };
export type Layout = 'us' | 'de';

const LETTERS: Record<Layout, Record<string, string>> = {
  us: { Backquote: '`', Minus: '-', Equal: '=', BracketLeft: '[', BracketRight: ']', Backslash: '\\', Semicolon: ';', Quote: "'", Comma: ',', Period: '.', Slash: '/', IntlBackslash: '<', KeyY: 'y', KeyZ: 'z' },
  // ^ and ´ are dead keys: they give no letter, so no shortcut.
  de: { Backquote: '^', Minus: 'ß', Equal: '´', BracketLeft: 'ü', BracketRight: '+', Backslash: '#', Semicolon: 'ö', Quote: 'ä', Comma: ',', Period: '.', Slash: '-', IntlBackslash: '<', KeyY: 'z', KeyZ: 'y' },
};
const caps = (codes: string[]): Cap[] => codes.map((code) => ({ code, w: 1 }));
const letters = (s: string) => caps([...s].map((l) => `Key${l}`));

export function rows(l: Layout): Cap[][] {
  const iso = l === 'de';
  return [
    [{ code: 'Escape', w: 1.5, fixed: 'Esc' }, ...caps(Array.from({ length: 12 }, (_, i) => `F${i + 1}`)).map((c) => (c.code === 'F10' ? { ...c, fixed: 'F10' } : c))],
    [{ code: 'Backquote', w: 1, ...(iso ? { fixed: '^' } : {}) }, ...caps([...'1234567890'].map((d) => `Digit${d}`)), { code: 'Minus', w: 1 }, { code: 'Equal', w: 1, ...(iso ? { fixed: '´' } : {}) }, { code: 'Backspace', w: 2 }],
    [{ code: 'Tab', w: 1.5, fixed: 'Tab' }, ...letters('QWERTYUIOP'), ...caps(['BracketLeft', 'BracketRight']), { code: 'Backslash', w: 1.5 }],
    [{ code: 'CapsLock', w: 1.75, fixed: 'Caps' }, ...letters('ASDFGHJKL'), ...caps(['Semicolon', 'Quote']), { code: 'Enter', w: 2.25 }],
    [{ code: 'ShiftLeft', w: iso ? 1.25 : 2.25 }, ...(iso ? caps(['IntlBackslash']) : []), ...letters('ZXCVBNM'), ...caps(['Comma', 'Period', 'Slash']), { code: 'ShiftRight', w: 2.75 }],
  ];
}
/** Space and the arrows; keys that are on no picture go in front of them. */
export const LAST: Cap[] = [{ code: 'Space', w: 6 }, ...caps(['ArrowLeft', 'ArrowUp', 'ArrowDown', 'ArrowRight'])];

/** The shortcut name of a key in the picture (see keyName), without Shift. */
export function nameOf(code: string, l: Layout): string {
  return LETTERS[l][code] ?? code.replace(/^(Key|Digit)/, '').toLowerCase();
}
export const guess = (lang: string): Layout => (/^de/i.test(lang) ? 'de' : 'us');
/** The layout a press fits: the one shown when it does, else the other when that does. */
export function fits(now: Layout, code: string, name: string): Layout {
  const says = (l: Layout) => nameOf(code, l) === name;
  const other = now === 'us' ? 'de' : 'us';
  return !says(now) && says(other) ? other : now;
}
