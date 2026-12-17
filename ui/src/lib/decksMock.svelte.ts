// MOCKUP ONLY: sample Pro DJ Link players for the Decks window (no linkscope yet).
export interface Deck {
  number: number; kind: 'player' | 'mixer'; name: string;
  bpm: number; trackBpm: number; pitch: number; playing: boolean; master: boolean; sync: boolean; onAir: boolean;
  track: { title: string; artist: string } | null; duration: number; pos: number; cues: number[];
  /** Detail waveform: 150 columns a second, 4 bytes each (height, r, g, b). */
  wave: Uint8Array | null;
}

function fakeWave(seconds: number, bpm: number, seed: number): Uint8Array {
  const n = Math.round(seconds * 150), out = new Uint8Array(n * 4);
  let r = seed;
  const rnd = () => ((r = (r * 1103515245 + 12345) & 0x7fffffff) / 0x7fffffff);
  const beat = 60 / bpm * 150;
  for (let f = 0; f < n; f++) {
    const sec = f / 150, part = Math.floor(sec / 30) % 4; // breakdown every few phrases
    const inBeat = (f % beat) / beat;
    const kick = part === 2 ? 0.15 : Math.exp(-inBeat * 6);
    const h = Math.min(1, 0.25 + 0.6 * kick + 0.2 * rnd()) * (part === 2 ? 0.55 : 1);
    out[f * 4] = Math.round(h * 255);
    // Low end blue/orange, hats white, like rekordbox colour waveforms.
    const bass = kick > 0.5;
    out[f * 4 + 1] = bass ? 255 : 120 + 100 * rnd();
    out[f * 4 + 2] = bass ? 140 : 160 + 80 * rnd();
    out[f * 4 + 3] = bass ? 40 : 255;
  }
  return out;
}

function deck(number: number, o: Partial<Deck>): Deck {
  return { number, kind: 'player', name: 'CDJ-3000', bpm: 0, trackBpm: 0, pitch: 0, playing: false, master: false, sync: false, onAir: false,
    track: null, duration: 0, pos: 0, cues: [], wave: null, ...o };
}

class DecksMock {
  found = $state(true);
  address = '192.168.1.2:8080';
  /** Found by mDNS (_linkscope._tcp). */
  host = 'Moriz-MacBook';
  t0 = performance.now();
  mixerAir = [true, true, false, false];
  decks: Deck[] = [
    deck(1, { bpm: 127.01, trackBpm: 126, pitch: 0.8, playing: true, master: true, onAir: true, track: { title: 'Midnight Ferry (Extended Mix)', artist: 'Kalla Moor' },
      duration: 372000, pos: 96000, cues: [32000, 64000, 160000], wave: fakeWave(372, 126, 7) }),
    deck(2, { bpm: 127.01, trackBpm: 124, pitch: 2.43, playing: true, sync: true, onAir: true, track: { title: 'Glasshouse', artist: 'Ode Varo' },
      duration: 318000, pos: 41000, cues: [15500, 46000], wave: fakeWave(318, 124, 3) }),
    deck(3, { bpm: 126.08, trackBpm: 128, pitch: -1.5, sync: true, track: { title: 'Tidal Room', artist: 'Mena Ruiz' },
      duration: 401000, pos: 0, cues: [0, 30000], wave: fakeWave(401, 128, 11) }),
    deck(4, {}),
  ];
}
export const decksMock = new DecksMock();
