// PROTOTYPE (console builder mockups): console layouts. A layout is a grid
// of blocks; each block is a row (or grid) of one kind of control that
// plays consecutive executors from `first`.
export type BlockKind = 'knobs' | 'faders' | 'pads' | 'keys';
export interface Block {
  kind: BlockKind;
  /** Place on the console grid, in grid units. */
  x: number; y: number; w: number; h: number;
  /** Controls in a row (knobs, faders, keys), or a cols x rows grid (pads). */
  count?: number; cols?: number; rows?: number;
  /** First executor; a grid steps `stride` per row (button grid width). */
  first: number; stride?: number;
  /** Which executor key a key or pad presses (0 = first). */
  key?: number;
  label?: string;
}
export interface ConsoleLayout { id: string; name: string; device?: string; cols: number; rows: number; blocks: Block[] }

export const CONSOLES: ConsoleLayout[] = [
  { id: 'f1', name: 'Traktor Kontrol F1', device: 'kontrol f1', cols: 8, rows: 21, blocks: [
    { kind: 'knobs', x: 0, y: 0, w: 8, h: 4, count: 4, first: 11, label: 'knobs 1.11-1.14' },
    { kind: 'faders', x: 0, y: 4, w: 8, h: 7, count: 4, first: 1, label: 'faders 1.1-1.4' },
    { kind: 'pads', x: 0, y: 11, w: 8, h: 8, cols: 4, rows: 4, first: 101, stride: 8, label: 'pads = ring' },
    { kind: 'keys', x: 0, y: 19, w: 8, h: 2, count: 4, first: 1, key: 2, label: 'Stop = key 3' },
  ] },
  { id: 'strips', name: 'Behringer X-Touch', device: 'x-touch', cols: 18, rows: 15, blocks: [
    { kind: 'knobs', x: 0, y: 0, w: 16, h: 4, count: 8, first: 11, label: 'knobs 1.11-1.18' },
    { kind: 'keys', x: 0, y: 4, w: 16, h: 1, count: 8, first: 1, key: 0 },
    { kind: 'keys', x: 0, y: 5, w: 16, h: 1, count: 8, first: 1, key: 1 },
    { kind: 'faders', x: 0, y: 6, w: 16, h: 9, count: 8, first: 1, label: 'faders 1.1-1.8' },
    { kind: 'faders', x: 16, y: 6, w: 2, h: 9, count: 1, first: 10 },
  ] },
  { id: 'apc', name: 'Akai APC mini mk2', device: 'apc mini', cols: 18, rows: 14, blocks: [
    { kind: 'pads', x: 0, y: 0, w: 16, h: 10, cols: 8, rows: 8, first: 101, stride: 8, label: 'pads 101-164' },
    { kind: 'faders', x: 0, y: 10, w: 18, h: 4, count: 9, first: 1, label: 'faders 1.1-1.9' },
  ] },
  { id: 'busk', name: 'Busking (touch only)', cols: 24, rows: 10, blocks: [
    { kind: 'knobs', x: 0, y: 0, w: 12, h: 4, count: 6, first: 11, label: 'speed and FX knobs' },
    { kind: 'faders', x: 0, y: 4, w: 12, h: 6, count: 6, first: 1 },
    { kind: 'pads', x: 12, y: 0, w: 12, h: 10, cols: 6, rows: 4, first: 101, stride: 8, label: 'colours and FX' },
  ] },
];
