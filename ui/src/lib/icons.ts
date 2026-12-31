// Every icon in Pult's own controls comes from here, drawn by components/Icon.svelte.
//
// One recipe: 24 x 24 grid, 2 px lines in the text colour, round ends, and one
// coloured part (--acc): what the icon is about. Yellow = selected, green = running.
// B() is the only solid part: a box that stands for a fixture or a pool object. Where
// the boxes are the selected fixtures, the button sets --acc to the selection yellow.
// A dashed line is an axis. A pool and its editor share one icon.
// Not from here: symbols the user puts on tiles (symbols.ts), gobos and preset
// pictures, because those are show content.
//
// Most shapes are Lucide's (ISC licence, (c) Lucide Icons and Contributors,
// https://lucide.dev/license); the ones made of boxes are Pult's own.

/** A solid box (fixture / object). */
const B = (x: number, y: number, s = 5) => `<rect x="${x}" y="${y}" width="${s}" height="${s}" rx="1" fill="var(--acc, currentColor)" stroke="none"/>`;
/** Where a box was. */
const O = (x: number, y: number, s = 4) => `<rect x="${x}" y="${y}" width="${s}" height="${s}" rx=".5" stroke-width="1" opacity=".6"/>`;
const L = (d: string) => `<path d="${d}"/>`;
/** An axis. */
const X = (d: string) => `<path d="${d}" stroke-width="1.5" stroke-dasharray="2.5 2.8"/>`;
/** Accent line and accent solid shape: the part of an icon that takes the colour. */
const AL = (d: string) => `<path d="${d}" stroke="var(--acc, currentColor)"/>`;
const AS = (d: string, o = '') => `<path d="${d}" fill="var(--acc, currentColor)" stroke="none"${o}/>`;
/** Arrowheads and chevrons are filled triangles: tip at x, y, pointing `a` degrees clockwise from up. */
const T = (x: number, y: number, a: number, k = 1) =>
  `<path d="M0 0 4 6.5H-4z" transform="translate(${x} ${y}) rotate(${a}) scale(${k})" fill="currentColor" stroke-width="1"/>`;
const dot = (x: number, y: number, r = 1.6) => `<circle cx="${x}" cy="${y}" r="${r}" fill="var(--acc, currentColor)" stroke="none"/>`;

export const ICONS = {
  // ---- Small marks (Lucide)
  // MA3 embedded presets: line over the arrow = takes values, under it = gives them.
  embedded: '<path d="M4 3h16"/><path d="M12 8v13"/><path d="m6 15 6 6 6-6"/>',
  embedSource: '<path d="M4 21h16"/><path d="M12 3v13"/><path d="m6 10 6 6 6-6"/>',
  embedBoth: '<path d="M4 2.5h16"/><path d="M4 21.5h16"/><path d="M12 6.5v11"/><path d="m7 12.5 5 5 5-5"/>',
  close: '<path d="M18 6 6 18"/><path d="m6 6 12 12"/>',
  check: '<path d="M20 6 9 17l-5-5"/>',
  menu: '<path d="M4 5h16"/><path d="M4 12h16"/><path d="M4 19h16"/>',
  more: '<circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/><circle cx="5" cy="12" r="1"/>',
  moreV: '<circle cx="12" cy="12" r="1"/><circle cx="12" cy="5" r="1"/><circle cx="12" cy="19" r="1"/>',
  grip: '<circle cx="9" cy="12" r="1"/><circle cx="9" cy="5" r="1"/><circle cx="9" cy="19" r="1"/><circle cx="15" cy="12" r="1"/><circle cx="15" cy="5" r="1"/><circle cx="15" cy="19" r="1"/>',
  lock: '<rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>',
  search: '<path d="m21 21-4.34-4.34"/><circle cx="11" cy="11" r="8"/>',
  back: '<path d="M10 5a2 2 0 0 0-1.344.519l-6.328 5.74a1 1 0 0 0 0 1.481l6.328 5.741A2 2 0 0 0 10 19h10a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2z"/><path d="m12 9 6 6"/><path d="m18 9-6 6"/>',
  target: '<line x1="2" x2="5" y1="12" y2="12"/><line x1="19" x2="22" y1="12" y2="12"/><line x1="12" x2="12" y1="2" y2="5"/><line x1="12" x2="12" y1="19" y2="22"/><circle cx="12" cy="12" r="7"/><circle cx="12" cy="12" r="3"/>',
  panel: '<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M15 3v18"/>',
  // ---- Presets (Lucide)
  all: '<path d="M12 5v14"/><path d="m18.065 8.496-12.125 7"/><path d="m5.94 8.504 12.125 7"/>',
  // ---- Actions (Lucide)
  copy: '<rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/>',
  duplicate: '<line x1="15" x2="15" y1="12" y2="18"/><line x1="12" x2="18" y1="15" y2="15"/><rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/>',
  trash: '<path d="M10 11v6"/><path d="M14 11v6"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/><path d="M3 6h18"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>',
  save: '<path d="M15.2 3a2 2 0 0 1 1.4.6l3.8 3.8a2 2 0 0 1 .6 1.4V19a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z"/><path d="M17 21v-7a1 1 0 0 0-1-1H8a1 1 0 0 0-1 1v7"/><path d="M7 3v4a1 1 0 0 0 1 1h7"/>',
  rename: '<path d="M13 21h8"/><path d="M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z"/>',
  eye: '<path d="M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0"/><circle cx="12" cy="12" r="3"/>',
  eyeOff: '<path d="M10.733 5.076a10.744 10.744 0 0 1 11.205 6.575 1 1 0 0 1 0 .696 10.8 10.8 0 0 1-1.444 2.49"/><path d="M14.084 14.158a3 3 0 0 1-4.242-4.242"/><path d="M17.479 17.499a10.75 10.75 0 0 1-15.417-5.151 1 1 0 0 1 0-.696 10.75 10.75 0 0 1 4.446-5.143"/><path d="m2 2 20 20"/>',
  lasso: '<path d="M3.704 14.467a10 8 0 1 1 3.115 2.375"/><path d="M7 22a5 5 0 0 1-2-3.994"/><circle cx="5" cy="16" r="2"/>',
  text: '<path d="M12 4v16"/><path d="M4 7V5a1 1 0 0 1 1-1h14a1 1 0 0 1 1 1v2"/><path d="M9 20h6"/>',
  pause: '<rect x="14" y="3" width="5" height="18" rx="1"/><rect x="5" y="3" width="5" height="18" rx="1"/>',
  link: '<path d="m11 6 1.5-1.5a5 5 0 0 1 8.415 3.51A5 5 0 0 1 19.5 11.5L18 13"/><path d="m13 18-1.5 1.5a5 5 0 0 1-8.415-3.51A5 5 0 0 1 4.5 12.5L6 11"/><path d="m9 15 6-6"/>',
  pointer: '<path d="M13.97 15.76a3 3 0 0 1 1.8-1.8l5.71-2.08a1 1 0 0 0-.1-1.8l-17-7a1 1 0 0 0-1.3 1.3l7 17a1 1 0 0 0 1.86-.04z"/>',
  network: '<rect x="16" y="16" width="6" height="6" rx="1"/><rect x="2" y="16" width="6" height="6" rx="1"/><rect x="9" y="2" width="6" height="6" rx="1"/><path d="M5 16v-3a1 1 0 0 1 1-1h12a1 1 0 0 1 1 1v3"/><path d="M12 12V8"/>',
  plus: '<path d="M5 12h14"/><path d="M12 5v14"/>',
  // ---- Arrows (filled)
  up: T(12, 6.5, 0, 1.7),
  right: T(17.5, 12, 90, 1.7),
  down: T(12, 17.5, 180, 1.7),
  left: T(6.5, 12, 270, 1.7),
  arrowUp: L('M12 9v12') + T(12, 2, 0, 1.3),
  arrowDown: L('M12 3v12') + T(12, 22, 180, 1.3),
  upDown: T(12, 3, 0, 1.2) + T(12, 21, 180, 1.2),
  swap: L('M8 7h13M3 17h13') + T(2, 7, 270) + T(22, 17, 90),
  expand: L('m9 15-3 3M15 9l3-3') + T(21.5, 2.5, 45, 1.15) + T(2.5, 21.5, 225, 1.15),
  refresh: L('M4 11a8 8 0 0 1 13.5-4.7M20 13a8 8 0 0 1-13.5 4.7') + T(20.8, 8.8, 135) + T(3.2, 15.2, 315),
  undo: L('M8 8h6.5a5.5 5.5 0 0 1 0 11H9') + T(2, 8, 270, 1.15),
  redo: L('M16 8H9.5a5.5 5.5 0 0 0 0 11H15') + T(22, 8, 90, 1.15),
  download: L('M12 3v7M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4') + T(12, 16.5, 180, 1.1),
  upload: L('M12 16V9M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4') + T(12, 2, 0, 1.1),
  shuffle: L('M2 18h2.5c5 0 6-12 11-12h.5M2 6h2.5c2 0 3.3 1.5 4.3 3.5M12 14.5c1 2 2 3.5 4 3.5') + T(22.5, 6, 90) + T(22.5, 18, 90),
  shift: '<path d="M12 3 21 12.5h-5V20H8v-7.5H3z" fill="currentColor"/>',
  // ---- Pult's own: windows. The coloured part says what the window is about.
  table: '<rect x="3" y="3" width="18" height="18" rx="2"/>' + L('M3 9h18M9 9v12') + AS('M11.5 11.5h7v2.5h-7zM11.5 16h7v2.5h-7z'),
  list: L('M11 5h10M11 12h10M11 19h10M3 5h3M3 19h3') + AS('M2.5 8.2v7.6L8 12z'),
  tracking: '<rect x="3" y="3" width="18" height="18" rx="2"/>' + AS('M6 6.5h7V9H6zM9 10.75h9v2.5H9zM6 15h5v2.5H6z'),
  cube: AS('M12 2.5 20.5 7.2 12 12 3.5 7.2z') + L('M12 2.3 20.7 7v10L12 21.7 3.3 17V7zM3.3 7 12 12l8.7-5M12 12v9.7'),
  cubeFront: '<path d="M3.5 7.2 12 12v9.5l-8.5-4.7z" fill="var(--acc, currentColor)" stroke="none"/>' + L('M12 2.5 20.5 7.2v9.6L12 21.5 3.5 16.8V7.2zM3.5 7.2 12 12l8.5-4.8M12 12v9.5'),
  cubeSide: '<path d="M20.5 7.2 12 12v9.5l8.5-4.7z" fill="var(--acc, currentColor)" stroke="none"/>' + L('M12 2.5 20.5 7.2v9.6L12 21.5 3.5 16.8V7.2zM3.5 7.2 12 12l8.5-4.8M12 12v9.5'),
  cubeTop: '<path d="M12 2.5 20.5 7.2 12 12 3.5 7.2z" fill="var(--acc, currentColor)" stroke="none"/>' + L('M12 2.5 20.5 7.2v9.6L12 21.5 3.5 16.8V7.2zM3.5 7.2 12 12l8.5-4.8M12 12v9.5'),
  stop: '<rect x="5.5" y="5.5" width="13" height="13" rx="1.5" fill="currentColor"/>',
  move: L('M12 8v8M8 12h8') + T(12, 2, 0, .95) + T(22, 12, 90, .95) + T(12, 22, 180, .95) + T(2, 12, 270, .95),
  clock: '<circle cx="12" cy="12" r="10"/>' + AL('M12 6v6l4 2.5'),
  palette: L('M12 22a1 1 0 0 1 0-20 10 9 0 0 1 10 9 5 5 0 0 1-5 5h-2.25a1.75 1.75 0 0 0-1.4 2.8l.3.4a1.75 1.75 0 0 1-1.4 2.8z')
    + dot(6.8, 12.5, 1.7) + dot(9, 7.5, 1.7) + dot(14, 6.6, 1.7) + dot(17.5, 10.5, 1.7),
  features: L('M3 5h18M3 12h18M3 19h18') + dot(15, 5, 3) + dot(7, 12, 3) + dot(13, 19, 3),
  curve: L('M5 16C5 8 10 5 16 5') + dot(5, 18.5, 3) + dot(18.5, 5, 3),
  faders: L('M5 3v18M12 3v18M19 3v18') + AS('M2 13h6v4H2zM9 6h6v4H9zM16 11h6v4h-6z'),
  masters: L('M3.34 19a10 10 0 1 1 17.32 0') + AL('m12 14 4-5') + dot(12, 14, 2),
  running: '<circle cx="12" cy="12" r="10"/>' + AS('M9.2 7v10l8-5z'),
  settings: '<path d="M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915"/>' + dot(12, 12, 3),
  decks: '<circle cx="12" cy="12" r="10"/>' + L('M6 12a6 6 0 0 1 2-4.5M18 12a6 6 0 0 1-2 4.5') + dot(12, 12, 3),
  keyboard: '<rect width="20" height="16" x="2" y="4" rx="2"/>' + L('M6 8.5h.01M10 8.5h.01M14 8.5h.01M18 8.5h.01M8 12h.01M12 12h.01M16 12h.01') + AL('M8 16h8'),
  terminal: L('m4 17 6-6-6-6') + AL('M12 19h8'),
  help: '<circle cx="12" cy="12" r="10"/>' + AL('M9 9.5a3 2.5 0 0 1 6 0c0 2-2 2-3 3.5M12 17h.01'),
  groups: L('M3 7V5a2 2 0 0 1 2-2h2M17 3h2a2 2 0 0 1 2 2v2M21 17v2a2 2 0 0 1-2 2h-2M7 21H5a2 2 0 0 1-2-2v-2') + B(6.5, 6.5) + B(12.5, 6.5) + B(9.5, 12.5),
  macro: L('M19 17V5a2 2 0 0 0-2-2H4M8 21h12a2 2 0 0 0 2-2v-1a1 1 0 0 0-1-1H11a1 1 0 0 0-1 1v1a2 2 0 1 1-4 0V5a2 2 0 1 0-4 0v2a1 1 0 0 0 1 1h3') + AL('M10.5 8H15M10.5 12H15'),
  pages: L('M12 5v16M20 19a2 2 0 0 0 2-2V5a2 2 0 0 0-2-2h-4a5 5 0 0 0-4 2 5 5 0 0 0-4-2H4a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h4a5 5 0 0 1 4 2 5 5 0 0 1 4-2z') + AS('M14.5 7h5v7.5h-5z'),
  views: '<rect width="7" height="9" x="3" y="3" rx="1"/><rect width="7" height="5" x="14" y="3" rx="1"/><rect width="7" height="5" x="3" y="16" rx="1"/>' + AS('M14 11h6a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1h-6a1 1 0 0 1-1-1v-9a1 1 0 0 1 1-1z'),
  brush: '<path d="m14.622 17.897-10.68-2.913"/>' + L('M18.376 2.622a1 1 0 1 1 3.002 3.002L17.36 9.643a.5.5 0 0 0 0 .707l.944.944a2.41 2.41 0 0 1 0 3.408l-.944.944a.5.5 0 0 1-.707 0L8.354 7.348a.5.5 0 0 1 0-.707l.944-.944a2.41 2.41 0 0 1 3.408 0l.944.944a.5.5 0 0 0 .707 0z') + AS('M9 8c-1.804 2.71-3.97 3.46-6.583 3.948a.507.507 0 0 0-.302.819l7.32 8.883a1 1 0 0 0 1.185.204C12.735 20.405 16 16.792 16 15') + L('M9 8c-1.804 2.71-3.97 3.46-6.583 3.948a.507.507 0 0 0-.302.819l7.32 8.883a1 1 0 0 0 1.185.204C12.735 20.405 16 16.792 16 15'),
  beam: '<circle cx="12" cy="12" r="10"/><path d="m14.31 8 5.74 9.94"/><path d="M9.69 8h11.48"/><path d="m7.38 12 5.74-9.94"/><path d="M9.69 16 3.95 6.06"/><path d="M14.31 16H2.83"/><path d="m16.62 12-5.74 9.94"/>' + dot(12, 12, 2.8),
  power: L('M18.4 6.6a9 9 0 1 1-12.77.04') + AL('M12 2v10'),
  position: L('M12 8V7M12 16v1M8 12H7M16 12h1') + T(12, 1.5, 0, .95) + T(22.5, 12, 90, .95) + T(12, 22.5, 180, .95) + T(1.5, 12, 270, .95) + dot(12, 12, 2.5),
  dimmer: '<circle cx="12" cy="12" r="10"/>' + AS('M12 5.5a6.5 6.5 0 0 1 0 13z'),
  focus: L('M3 7V5a2 2 0 0 1 2-2h2M17 3h2a2 2 0 0 1 2 2v2M21 17v2a2 2 0 0 1-2 2h-2M7 21H5a2 2 0 0 1-2-2v-2') + dot(12, 12, 4),
  // ---- Arrange (Layout view): boxes are the picked elements
  alignLeft: L('M3 3v18') + AS('M6 5h14v5H6zM6 14h8v5H6z'),
  alignCentre: L('M12 1.5v2M12 11v2M12 20.5v2') + AS('M5 5h14v5H5zM8 14h8v5H8z'),
  alignRight: L('M21 3v18') + AS('M4 5h14v5H4zM10 14h8v5h-8z'),
  alignTop: L('M3 3h18') + AS('M5 6h5v14H5zM14 6h5v8h-5z'),
  alignMiddle: L('M1.5 12h2M11 12h2M20.5 12h2') + AS('M5 5h5v14H5zM14 8h5v8h-5z'),
  alignBottom: L('M3 21h18') + AS('M5 4h5v14H5zM14 10h5v8h-5z'),
  spreadX: L('M3 3v18M21 3v18') + AS('M9.5 6h5v12h-5z'),
  spreadY: L('M3 3h18M3 21h18') + AS('M6 9.5h12v5H6z'),
  line: B(1.5, 9.5) + B(9.5, 9.5) + B(17.5, 9.5),
  grid: [4, 15].flatMap((y) => [1.5, 9.5, 17.5].map((x) => B(x, y))).join(''),
  circle: [[12, 4], [19, 9], [16.5, 18], [7.5, 18], [5, 9]].map(([x, y]) => dot(x, y, 2.6)).join(''),
  fromStage: L('M2 21h20M4 3h16') + AS('M10.5 5h3l3 13h-9z'),
  // ---- Phaser editor tools
  sineFlipX: L('M2 17c3-14 6-14 8-7') + X('M12 2v20') + AL('M22 17c-3-14-6-14-8-7'),
  sineFlipY: L('M3 10c4-9 14-9 18 0') + X('M2 12.5h20') + AL('M3 15c4 9 14 9 18 0'),
  handles: L('M4 19C8 4 16 4 20 19') + AL('M6 6h12') + dot(6, 6, 2.5) + dot(18, 6, 2.5),
  selGrid: [3, 9.5, 16].flatMap((y) => [3, 9.5, 16].map((x) => B(x, y))).join(''),
  matricks: L('M7 3H3v18h4M17 3h4v18h-4') + B(7, 6.5, 4.5) + O(13, 7) + O(7.5, 13.5) + B(12.5, 13, 4.5),
  layout: '<rect x="2.5" y="2.5" width="19" height="19" rx="2"/>' + B(6, 6, 4.5) + B(13.5, 9.75, 4.5) + B(6, 13.5, 4.5),
  alignBar: L('M3 21h18') + AS('M4 15h3v4H4zM10.5 10h3v9h-3zM17 4h3v15h-3z'),
  /** Range preset (MA3 MAgic): values run from the first point to the last. */
  range: L('M5 18 19 6') + dot(5, 18, 3.4) + dot(19, 6, 3.4),
  sine: L('M2 12c2.2-9.5 6.5-9.5 10 0s7.8 9.5 10 0') + dot(12, 12, 3),
  knob: L('M6 19.5a9.5 9.5 0 1 1 12 0') + AL('M12 12.5V7') + dot(12, 13, 2.5),
  gobo: '<circle cx="12" cy="12" r="9.5"/>' + dot(12, 7.3, 2) + dot(16.7, 12, 2) + dot(12, 16.7, 2) + dot(7.3, 12, 2),
  color: '<circle cx="12" cy="8.3" r="5.3" fill="var(--acc, currentColor)" stroke="none"/><circle cx="12" cy="8.3" r="5.3"/><circle cx="7.8" cy="15.3" r="5.3"/><circle cx="16.2" cy="15.3" r="5.3"/>',
  // ---- Phaser editor layers: abs = a point in the plane, rel = a step away from where it was
  abs: L('M3.5 2.5v18h18') + dot(13.5, 9.5, 3.2),
  rel: '<circle cx="5" cy="19" r="2.5"/>' + L('M8.5 15.5l3-3') + T(15, 9, 45, 1.1) + dot(19, 5, 3.2),
  absRel: L('M3.5 2.5v18h18') + '<circle cx="8.5" cy="15.5" r="1.8"/>' + L('M11.5 12.5l1-1') + T(15.5, 8.5, 45, .95) + dot(19, 5, 3.2),
  // ---- Surfaces: the controls a surface is made of
  encoder: dot(12, 12, 3.5) + L('M5 18.5A9.5 9.5 0 1 1 19 18.5') + T(3.4, 20.8, 218, .7) + T(20.6, 20.8, 142, .7),
  key: '<rect x="2" y="6.5" width="20" height="11" rx="2"/>' + AL('M8 12h8'),
  pad: [[3, 3], [13.5, 3], [3, 13.5]].map(([x, y]) => `<rect x="${x}" y="${y}" width="7.5" height="7.5" rx="1.5"/>`).join('') + '<rect x="12.5" y="12.5" width="9.5" height="9.5" rx="2" fill="var(--acc, currentColor)" stroke="none"/>',
  // ---- Menu pages
  menuCog: '<path fill-rule="evenodd" d="M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915M12 8.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7z" fill="var(--acc, currentColor)" stroke="var(--acc, currentColor)" stroke-width="1"/>',
  backup: '<rect width="20" height="5" x="2" y="3" rx="1"/>' + L('M4 8v11a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8') + AL('M10 12h4'),
  plug: L('M12 22v-5M15 8V2M9 8V2') + '<path d="M17 8a1 1 0 0 1 1 1v4a4 4 0 0 1-4 4h-4a4 4 0 0 1-4-4V9a1 1 0 0 1 1-1z" fill="var(--acc, currentColor)" stroke="var(--acc, currentColor)"/>',
  dmx: '<circle cx="12" cy="12" r="10"/>' + dot(7.5, 10.5, 1.9) + dot(16.5, 10.5, 1.9) + dot(12, 16.5, 1.9) + L('M12 2v2.5'),
  input: L('M11 3h8a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2h-8') + AL('M2 12h7') + AS('M15.5 12 8 7.2v9.6z'),
  surface: '<rect x="2" y="3" width="20" height="18" rx="2"/>' + L('M7 7v10M12 7v10') + AS('M4.8 12h4.4v3H4.8zM9.8 8.5h4.4v3H9.8zM16 7h3v3h-3zM16 14h3v3h-3z'),
  display: '<rect width="20" height="14" x="2" y="3" rx="2"/>' + L('M8 21h8M12 17v4') + AS('M5.5 6.5h5.5v7H5.5zM13 6.5h5.5v3H13z'),
  edit: L('M12 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7') + AL('M18.375 2.625a1 1 0 0 1 3 3l-9.013 9.014a2 2 0 0 1-.853.505l-2.873.84a.5.5 0 0 1-.62-.62l.84-2.873a2 2 0 0 1 .506-.852z'),
  // ---- Selection grid tools (Pult's own)
  gridFrom: B(3, 3) + B(16, 5) + B(9.5, 12) + L('M3 21h18'),
  gridById: '<g stroke-width="1.7">' + L('M3 5.5 5 4v7M9.5 5c.8-1.3 4-1.2 4 .8 0 1.7-4 3-4 5.2h4M17.5 4h4L19 7c3.5-.2 3.3 4 .2 4-.9 0-1.6-.4-2-1') + '</g>' + B(2.5, 15.5) + B(9.5, 15.5) + B(16.5, 15.5),
  gridByRow: L('M3 6h17L4 18h11') + T(21.5, 18, 90),
  gridByCol: L('M6 3v17L18 4v11') + T(18, 21.5, 180),
  gridGaps: B(.5, 9.5) + B(18.5, 9.5) + T(11.5, 12, 90, .75) + T(12.5, 12, 270, .75),
  gridOrigin: L('M3 21V3h18M14 14l-2-2') + T(7, 7, 315) + B(15.5, 15.5),
  gridLeft: L('M3 3v18') + B(6, 5) + B(12.5, 5) + B(6, 14),
  gridCentre: L('M12 1v2M12 21v2') + B(6, 5) + B(13, 5) + B(9.5, 14),
  gridRight: L('M21 3v18') + B(13, 5) + B(6.5, 5) + B(13, 14),
  gridSwap: B(2.5, 2.5) + B(2.5, 9.5) + B(2.5, 16.5) + O(10, 3) + O(17, 3) + L('M19.5 11c0 4.5-1 6.5-3.5 7') + T(10.5, 18.5, 270),
  gridTurnL: B(9.5, 10.5) + L('M5.5 11.5A7.5 7.5 0 1 1 18.5 16.5') + T(4.5, 18, 185),
  gridTurnR: B(9.5, 10.5) + L('M18.5 11.5A7.5 7.5 0 1 0 5.5 16.5') + T(19.5, 18, 175),
  gridFlipX: X('M12 2v20') + O(3.5, 6) + O(3.5, 14) + B(15.5, 5.5) + B(15.5, 13.5),
  gridFlipY: X('M2 12h20') + O(6, 3.5) + O(14, 3.5) + B(5.5, 15.5) + B(13.5, 15.5),
  gridDouble: B(6, 4) + B(13, 4) + L('M8 17h8') + T(1.5, 17, 270) + T(22.5, 17, 90),
  gridHalve: B(3, 4) + B(16, 4) + L('M2 17h2M22 17h-2') + T(10.5, 17, 90) + T(13.5, 17, 270),
  gridSymm: L('M12 1v2.5M12 20.5v2.5') + B(3, 13.5) + B(9.5, 13.5) + B(16, 13.5) + B(6, 5.5) + B(13, 5.5),
};
export type IconName = keyof typeof ICONS;
