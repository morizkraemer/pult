// Key layouts for the screen keyboard (canvas board A and B1), QWERTY.
// Every row adds up to the same width in key units, so every key has the
// same size and the rows are offset as on a real keyboard. Pure data, tested.

export type KeyLayer = 'abc' | 'accents' | 'symbols' | 'numbers';
export type KeyAct = 'back' | 'del' | 'shift' | 'enter' | 'space' | 'left' | 'right' | 'home' | 'end' | 'clear' | 'size'
  | 'accents' | 'symbols' | 'numbers' | 'abc';
/** A key: text it types, or an action; `w` in key units; null label = a gap. */
export interface Key { label: string | null; text?: string; act?: KeyAct; w?: number; tone?: 'fn' | 'ok' | 'on' }

const t = (s: string): Key => ({ label: s, text: s });
const keys = (s: string) => s.split(' ').map(t);
const gap = (w: number): Key => ({ label: null, w });
const fn = (label: string, act: KeyAct, w = 1, tone: Key['tone'] = 'fn'): Key => ({ label, act, w, tone });

const LETTERS = {
  r1: 'Q W E R T Y U I O P', r2: 'A S D F G H J K L', r3: 'Z X C V B N M',
};
// Accents and symbols take the letters' places (no key moves).
const ACCENTS = {
  r1: 'Ä Ö Ü ß É È Ê À Á Â', r2: 'Ç Ñ Ø Å Æ Ó Ò Í Ú', r3: 'Œ Ë Ï Ô Û Ì Ù',
};
const SYMBOLS = {
  r1: '! @ € $ % ( ) [ ] =', r2: '" : ; < > ~ ^ | \\', r3: '{ } ` £ ° § ²',
};

function fullRows(l: typeof LETTERS, layer: KeyLayer): Key[][] {
  const lower = layer === 'abc' || layer === 'accents';
  const k = (s: string) => keys(s).map((x) => ({ ...x, text: lower ? x.text!.toLowerCase() : x.text }));
  return [
    [...keys('1 2 3 4 5 6 7 8 9 0 - _ .'), fn('⌫', 'back', 2)],
    [gap(0.5), ...k(l.r1), t('/'), t('&'), fn('Del', 'del', 2.5)],
    [gap(1), ...k(l.r2), t("'"), fn('OK', 'enter', 4, 'ok')],
    [fn('⇧ Shift', 'shift', 2.5), ...k(l.r3), ...keys(', + # ? *'), gap(0.5)],
    [fn('ÄÖÜ', 'accents', 1.5, layer === 'accents' ? 'on' : 'fn'), fn('!@€', 'symbols', 1.5, layer === 'symbols' ? 'on' : 'fn'),
      fn('Home', 'home'), fn('◀', 'left'), { label: 'Space', act: 'space', w: 5 }, fn('▶', 'right'), fn('End', 'end'),
      fn('Clear', 'clear', 1.5), fn('Compact', 'size', 1.5)],
  ];
}

function compactRows(l: typeof LETTERS, layer: KeyLayer): Key[][] {
  if (layer === 'numbers') {
    return [
      keys('1 2 3 4 5 6 7 8 9 0'),
      keys('- _ / & \' + # ? ! @'),
      [fn('ÄÖÜ', 'accents', 1.5), ...keys('( ) : ; , " *'), fn('⌫', 'back', 1.5)],
      [fn('ABC', 'abc', 1.5, 'on'), fn('Full', 'size', 1.5), { label: 'Space', act: 'space', w: 4 }, t('.'), fn('OK', 'enter', 2, 'ok')],
    ];
  }
  const lower = layer === 'abc' || layer === 'accents';
  const k = (s: string) => keys(s).map((x) => ({ ...x, text: lower ? x.text!.toLowerCase() : x.text }));
  return [
    k(l.r1),
    [gap(0.5), ...k(l.r2), gap(0.5)],
    [fn('⇧', 'shift', 1.5), ...k(l.r3), fn('⌫', 'back', 1.5)],
    [fn(layer === 'abc' ? '123' : 'ABC', layer === 'abc' ? 'numbers' : 'abc', 1.5), fn('Full', 'size', 1.5),
      { label: 'Space', act: 'space', w: 4 }, t('.'), fn('OK', 'enter', 2, 'ok')],
  ];
}

const SOURCES: Record<KeyLayer, typeof LETTERS> = { abc: LETTERS, accents: ACCENTS, symbols: SYMBOLS, numbers: LETTERS };

export function keyRows(size: 'full' | 'compact', layer: KeyLayer): Key[][] {
  // Full has no 123 layer (it has a number row).
  const l = size === 'full' && layer === 'numbers' ? 'abc' : layer;
  return size === 'full' ? fullRows(SOURCES[l], l) : compactRows(SOURCES[l], l);
}

/** Width of a row in key units. */
export const rowUnits = (row: Key[]) => row.reduce((n, k) => n + (k.w ?? 1), 0);

export const keyLayers: KeyLayer[] = ['abc', 'accents', 'symbols', 'numbers'];
