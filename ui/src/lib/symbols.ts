// Pult's built-in symbols (MA3 has a Symbols pool). Drawn on a 24 x 24 grid:
// they are used as a CSS mask (HTML tiles) or filled with currentColor (Layout
// SVG), so the appearance's image colour tints them. Opacity makes half tones.
// Lighting groups are Pult's own drawings; "More" comes from Material Design
// Icons (Pictogrammers, Apache-2.0).
import {
  mdiSpotlight, mdiSpotlightBeam, mdiTrackLight, mdiLightFloodDown, mdiLightFloodUp, mdiStringLights, mdiLedStripVariant, mdiLightbulbOn, mdiCeilingLight, mdiGlobeLight, mdiLavaLamp, mdiFloorLampTorchiere, mdiDeskLamp, mdiFlashlight, mdiLighthouseOn, mdiFan, mdiPalette, mdiEyedropper, mdiInvertColors, mdiGradientHorizontal, mdiContrastCircle, mdiBrightness6, mdiCameraIris, mdiBlur, mdiRotate3dVariant, mdiKnob, mdiTuneVertical, mdiSineWave, mdiSquareWave, mdiSawtoothWave, mdiTriangleWave, mdiSync, mdiMotionPlay, mdiLightningBolt, mdiFirework, mdiTimerSand, mdiSmoke, mdiWeatherFog, mdiWeatherHazy, mdiWeatherLightning, mdiWeatherSnowyHeavy, mdiSnowflake, mdiWeatherNight, mdiWeatherSunset, mdiWeatherWindy, mdiWater, mdiCandle, mdiPartyPopper, mdiTheater, mdiDramaMasks, mdiProjector, mdiMovieRoll, mdiTicket, mdiMusic, mdiGuitarElectric, mdiPiano, mdiMicrophoneVariant, mdiHeadphones, mdiSpeaker, mdiMetronome, mdiRecordPlayer, mdiDiscPlayer, mdiDanceBallroom, mdiHumanFemaleDance, mdiAccountGroup, mdiHumanGreeting, mdiHandWave, mdiHeartPulse, mdiCrown, mdiSkull, mdiGhost, mdiRocketLaunch, mdiBalloon, mdiGlassCocktail, mdiBeer, mdiPineTree, mdiFlower, mdiEmoticonHappy, mdiHome, mdiFireCircle, mdiCloud, mdiLightningBoltCircle, mdiPan, mdiImageFilterCenterFocus,
  mdiSkipNext, mdiSkipPrevious, mdiFastForward, mdiRewind, mdiPower, mdiToggleSwitch, mdiLightbulbOff, mdiFlashOff, mdiRepeat, mdiRecord, mdiUndo, mdiSwapHorizontal, mdiGestureTap, mdiEraser, mdiContentSave, mdiLock, mdiLockOpenVariant, mdiVolumeHigh, mdiVolumeOff, mdiWhiteBalanceIncandescent, mdiWhiteBalanceSunny, mdiEyeOff, mdiHandClap, mdiMusicClefTreble, mdiSaxophone, mdiTrumpet, mdiViolin, mdiBullhorn, mdiPodium, mdiPresentation, mdiCurtains, mdiCamera, mdiTelevision, mdiSilverwareForkKnife, mdiCoffee, mdiDoorOpen, mdiCakeVariant, mdiRing, mdiPumpkin, mdiBat, mdiPeace, mdiBomb, mdiCity, mdiFlagVariant, mdiFlagCheckered,
} from '@mdi/js';

export type SymbolGroup = 'Fixtures' | 'Beams' | 'Attributes' | 'Effects' | 'Moves' | 'MAtricks' | 'Align & select' | 'Playback' | 'Atmosphere' | 'Show' | 'Signs & shapes' | 'More';
export const SYMBOL_GROUPS: SymbolGroup[] = ['Fixtures', 'Beams', 'Attributes', 'Effects', 'Moves', 'MAtricks', 'Align & select', 'Playback', 'Atmosphere', 'Show', 'Signs & shapes', 'More'];
export type Symbol = { key: string; name: string; svg: string; group: SymbolGroup };

const S = (body: string) => body;
/** A stroked line in the symbol colour. */
const L = (d: string, w = 2, extra = '') => `<path d="${d}" fill="none" stroke="currentColor" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round"${extra}/>`;
/** A circle as a sub-path (for even-odd holes). */
const C = (cx: number, cy: number, r: number) => `M${cx - r} ${cy}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0z`;
const H = (d: string, op = '') => `<path fill-rule="evenodd" d="${d}"${op ? ` opacity="${op}"` : ''}/>`;
const range = (n: number) => Array.from({ length: n }, (_, i) => i);
/** Moving-head yoke and base under a head drawn by the caller. */
const YOKE = '<path d="M5 21h14v2H5z"/><path d="M5.5 10h2v11h-2zM16.5 10h2v11h-2z"/>';
/** Mirror ball facets: a grid of squares inside a circle. */
const facets = () => {
  let d = '';
  for (const y of range(6)) for (const x of range(6)) {
    const cx = 4.3 + x * 3.1 + 1.25, cy = 6.3 + y * 3.1 + 1.25;
    if (Math.hypot(cx - 12, cy - 14) < 8.6) d += `M${(cx - 1.25).toFixed(2)} ${(cy - 1.25).toFixed(2)}h2.5v2.5h-2.5z`;
  }
  return `<path d="${d}"/>`;
};
/** Six fixtures as bars, with a wider gap after every `set` bars; `copy` ones in half tone. */
const bars = (heights: number[], copy: (i: number) => boolean, set: number) => {
  const gaps = 6 / set - 1, w = (22 - (5 - gaps) * 0.6 - gaps * 2) / 6;
  return heights.map((h, i) => {
    const x = 1 + i * (w + 0.6) + Math.floor(i / set) * 1.4;
    return `<rect x="${x.toFixed(2)}" y="${20 - h}" width="${w.toFixed(2)}" height="${h}"${copy(i) ? ' opacity=".5"' : ''}/>`;
  }).join('');
};
/** Align: five fixtures as bars that go up (+) or down (-) from a line at `base`. */
const align = (values: number[], base = 20) => values.map((v, i) => `<rect x="${(1 + i * 4.5).toFixed(1)}" y="${base - Math.max(v, 0)}" width="4" height="${Math.abs(v)}"/>`).join('');
/** Selections: a block of 4 x 3 fixtures, the ones not picked in low tone. */
const pick = (on: (x: number, y: number) => boolean) => range(12).map((i) => {
  const x = i % 4, y = Math.floor(i / 4);
  return `<rect x="${(1 + x * 5.8).toFixed(1)}" y="${(3.7 + y * 5.8).toFixed(1)}" width="4.6" height="4.6" rx="1"${on(x, y) ? '' : ' opacity=".28"'}/>`;
}).join('');
/** A row of beams from the floor (or hanging, `down`): [where the lamp is, where the beam ends], left to right. */
const beams = (list: [number, number][], down = false, w = 1.5) => {
  const y = (v: number) => (down ? 24 - v : v);
  return `<path d="M1 ${down ? 1 : 20.5}h22v2.5H1z"/>` + list.map(([a, b]) => `<path d="M${a - 0.6} ${y(20)}h1.2L${b + w} ${y(1)}h${-2 * w}z" opacity=".7"/>`).join('');
};
/** A person at (12, y) that a beam falls on. */
const lit = (beam: string, y = 13) => `<g opacity=".5">${beam}</g><circle cx="12" cy="${y}" r="2.7"/><path d="M7 ${y + 8.5}a5 5 0 0 1 10 0z"/>`;

const OWN: Symbol[] = [
  // ---- fixtures
  { group: 'Fixtures', key: 'bulb', name: 'Bulb', svg: S('<path d="M12 2a7 7 0 0 0-4 12.7V17h8v-2.3A7 7 0 0 0 12 2z"/><rect x="8.5" y="18.5" width="7" height="1.8" rx=".9"/><rect x="9.5" y="21.2" width="5" height="1.6" rx=".8"/>') },
  { group: 'Fixtures', key: 'par', name: 'Par', svg: S('<path fill-rule="evenodd" d="M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18zm0 3.5a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11z"/><circle cx="12" cy="12" r="5.5" opacity=".45"/>') },
  { group: 'Fixtures', key: 'ledpar', name: 'LED par', svg: H(C(12, 12, 10) + C(12, 12, 1.7) + range(6).map((i) => C(+(12 + 5.2 * Math.cos(i * Math.PI / 3)).toFixed(2), +(12 + 5.2 * Math.sin(i * Math.PI / 3)).toFixed(2), 1.7)).join('')) },
  { group: 'Fixtures', key: 'fresnel', name: 'Fresnel', svg: S('<rect x="3" y="7" width="12" height="10" rx="1.5"/><rect x="15" y="5.5" width="3.5" height="13" rx="1"/><path d="M18.5 8h1.2v8h-1.2z" opacity=".5"/>' + L('M9 17v4M5.5 21h7M1.5 10v4')) },
  { group: 'Fixtures', key: 'profile', name: 'Profile', svg: S('<rect x="1.5" y="7.5" width="8.5" height="9" rx="1.2"/><rect x="10" y="9.5" width="8" height="5"/><rect x="18" y="8" width="4.5" height="8" rx="1"/><path d="M7 5h1.6v2.5H7zM7 16.5h1.6V19H7z"/>' + L('M6 16.5V21M3 21h6')) },
  { group: 'Fixtures', key: 'followspot', name: 'Followspot', svg: S('<rect x="2" y="6.5" width="15" height="6" rx="1.2" transform="rotate(-12 12 9.5)"/><rect x="16.5" y="3" width="4" height="8" rx="1" transform="rotate(-12 18.5 7)"/>' + L('M10 12.5 5 22M10 12.5l5 9.5M10 12.5V22')) },
  { group: 'Fixtures', key: 'spot', name: 'Spot', svg: S('<path d="M7 3h10l-1.5 6h-7z"/><path d="M9.5 10h5L20 22H4z" opacity=".55"/>') },
  { group: 'Fixtures', key: 'wash', name: 'Wash', svg: S('<path d="M5 3h14l-2 5H7z"/><path d="M7 9h10l6 13H1z" opacity=".5"/>') },
  { group: 'Fixtures', key: 'movinghead', name: 'Moving head', svg: S('<path d="M5 20h14v2H5z"/><path d="M6 8h2v12H6zM16 8h2v12h-2z"/><circle cx="12" cy="11" r="5"/>') },
  { group: 'Fixtures', key: 'mhwash', name: 'Wash head', svg: YOKE + H(C(12, 10, 6.5) + range(7).map((i) => (i ? C(+(12 + 3.6 * Math.cos(i * Math.PI / 3)).toFixed(2), +(10 + 3.6 * Math.sin(i * Math.PI / 3)).toFixed(2), 1.3) : C(12, 10, 1.3))).join('')) },
  { group: 'Fixtures', key: 'mhspot', name: 'Spot head', svg: YOKE + H(C(12, 10, 6.5) + C(12, 10, 3.6)) + '<circle cx="12" cy="10" r="3.6" opacity=".45"/>' },
  { group: 'Fixtures', key: 'mhbeam', name: 'Beam head', svg: S('<path d="M5 21h14v2H5z"/><path d="M5.5 14h2v7h-2zM16.5 14h2v7h-2z"/><circle cx="12" cy="15.5" r="4.5"/><path d="M11 1h2v10h-2z" opacity=".6"/>') },
  { group: 'Fixtures', key: 'scanner', name: 'Scanner', svg: S('<rect x="1.5" y="9" width="13" height="6" rx="1"/><path d="m14.5 8.5 4-2.5 1.2 1.6-3.7 3z"/><path d="m18 7 4.5 13h-2L17 8z" opacity=".55"/>') },
  { group: 'Fixtures', key: 'batten', name: 'LED batten', svg: H('M1 8.5h22a1 1 0 0 1 0 0v7H1z' + range(6).map((i) => C(3.4 + i * 3.45, 12, 1.4)).join('')) },
  { group: 'Fixtures', key: 'pixelbar', name: 'Pixel bar', svg: S('<path d="M1 8.5h22v7H1z" opacity=".35"/>' + range(6).map((i) => `<rect x="${1.8 + i * 3.6}" y="9.5" width="2.8" height="5" opacity="${(1 - i * 0.13).toFixed(2)}"/>`).join('')) },
  { group: 'Fixtures', key: 'sunstrip', name: 'Sunstrip', svg: S('<rect x="1" y="12" width="22" height="5" rx="1"/>' + range(5).map((i) => `<circle cx="${3.6 + i * 4.2}" cy="9.5" r="2"/>`).join('')) },
  { group: 'Fixtures', key: 'pixeltube', name: 'Pixel tube', svg: S('<rect x="10" y="1" width="4" height="22" rx="2" opacity=".35"/>' + range(5).map((i) => `<rect x="10.6" y="${2 + i * 4.1}" width="2.8" height="3.4" rx=".6"/>`).join('')) },
  { group: 'Fixtures', key: 'matrix', name: 'Matrix panel', svg: H('M2 2h20v20H2z' + range(4).flatMap((y) => range(4).map((x) => C(5.75 + x * 4.17, 5.75 + y * 4.17, 1.4))).join('')) },
  { group: 'Fixtures', key: 'blinder', name: 'Blinder', svg: S('<path fill-rule="evenodd" d="M2 5h20v14H2zm5.5 4a3 3 0 1 0 0 6 3 3 0 0 0 0-6zm9 0a3 3 0 1 0 0 6 3 3 0 0 0 0-6z"/><circle cx="7.5" cy="12" r="3" opacity=".45"/><circle cx="16.5" cy="12" r="3" opacity=".45"/>') },
  { group: 'Fixtures', key: 'blinder4', name: 'Blinder 4', svg: H('M2 2h20v20H2z' + C(7.5, 7.5, 3.6) + C(16.5, 7.5, 3.6) + C(7.5, 16.5, 3.6) + C(16.5, 16.5, 3.6)) + range(4).map((i) => `<circle cx="${i % 2 ? 16.5 : 7.5}" cy="${i > 1 ? 16.5 : 7.5}" r="3.6" opacity=".45"/>`).join('') },
  { group: 'Fixtures', key: 'strobe', name: 'Strobe', svg: S('<path d="M13 1 4 14h6l-2 9 10-13h-6z"/>') },
  { group: 'Fixtures', key: 'atomic', name: 'Strobe unit', svg: H('M2 8h20v10H2zM4 10v6h16v-6z') + '<rect x="5.5" y="12" width="13" height="2" rx="1"/>' + L('M12 2.5v3M5.5 3.5l1.5 2.5M18.5 3.5 17 6', 1.6) },
  { group: 'Fixtures', key: 'flood', name: 'Cyc / flood', svg: S('<path d="M4 17h16v5H4z"/><path d="M4 17 1 2h22l-3 15z" opacity=".5"/>') },
  { group: 'Fixtures', key: 'laser', name: 'Laser', svg: S('<rect x="2" y="16" width="6" height="5" rx="1"/><path d="M7 17 22 3l.7.7L7.7 18zM7 18.5 22 10v1L7.5 19.4zM7.4 19.4 21.5 18v1z"/>') },
  { group: 'Fixtures', key: 'uv', name: 'UV tube', svg: S('<rect x="2" y="5" width="20" height="4" rx="2"/><path d="M3 9h18v1.5H3z" opacity=".5"/>' + L('M5 13.5v2M9 13.5v4M12 13.5v6M15 13.5v4M19 13.5v2', 1.6, ' stroke-dasharray="1.5 1.5"')) },
  { group: 'Fixtures', key: 'mirrorball', name: 'Mirror ball', svg: L('M12 1v4.5', 1.4) + '<circle cx="12" cy="14" r="8.6" opacity=".35"/>' + facets() },
  { group: 'Fixtures', key: 'truss', name: 'Truss', svg: S('<path d="M1 6h22v2H1zM1 16h22v2H1z"/>' + L('M2 7l4 10 4-10 4 10 4-10 4 10', 1.5)) },
  { group: 'Fixtures', key: 'dmx', name: 'DMX', svg: H(C(12, 12, 10) + C(12, 7, 1.5) + C(7.2, 10.6, 1.5) + C(16.8, 10.6, 1.5) + C(9.1, 16.2, 1.5) + C(14.9, 16.2, 1.5)) },
  // ---- beams
  { group: 'Beams', key: 'beamdown', name: 'Down', svg: S('<path d="M2 1h20v2.5H2z"/>' + range(4).map((i) => `<path d="M${3.2 + i * 5.5} 4h2.6l1 18h-4.6z" opacity=".7"/>`).join('')) },
  { group: 'Beams', key: 'fanout', name: 'Fan out', svg: S('<path d="M2 20.5h20V23H2z"/>' + [-50, -25, 0, 25, 50].map((a) => `<path d="M10.8 20 9.5 1h5L13.2 20z" opacity=".7" transform="rotate(${a} 12 20.5)"/>`).join('')) },
  { group: 'Beams', key: 'fanin', name: 'Fan in', svg: S('<path d="M1 20.5h22V23H1z"/>' + [2, 7, 12, 17, 22].map((x) => `<path d="M${x - 1.2} 20.5h2.4L12.6 2h-1.2z" opacity=".6"/>`).join('')) },
  { group: 'Beams', key: 'crossbeam', name: 'Cross', svg: S('<path d="M1 20.5h22V23H1z"/><path d="M2 20.5h3.5L22 2h-2z" opacity=".7"/><path d="M18.5 20.5H22L4 2H2z" opacity=".7"/>') },
  { group: 'Beams', key: 'ballyhoo', name: 'Ballyhoo', svg: L('M4 8a9 9 0 0 1 16 0M20 16a9 9 0 0 1-16 0') + S('<path d="M20.6 3.5 21 9.5l-5.7-1.8zM3.4 20.5 3 14.5l5.7 1.8z"/><circle cx="12" cy="12" r="2.5"/>') },
  { group: 'Beams', key: 'floorwash', name: 'Floor', svg: S('<ellipse cx="12" cy="19.5" rx="10.5" ry="3"/><path d="M9.5 1h5l6 17.5h-17z" opacity=".45"/>') },
  { group: 'Beams', key: 'audience', name: 'Audience', svg: S('<circle cx="12" cy="9" r="4"/>' + L('M12 1v2M4.5 4l1.4 1.4M19.5 4l-1.4 1.4M2 10h2M20 10h2', 1.8) + '<path d="M2 23a4 4 0 0 1 6 0zM9 23a4 4 0 0 1 6 0zM16 23a4 4 0 0 1 6 0z"/><circle cx="5" cy="18.5" r="1.8"/><circle cx="12" cy="18.5" r="1.8"/><circle cx="19" cy="18.5" r="1.8"/>') },
  { group: 'Beams', key: 'tight', name: 'Tight beam', svg: S('<path d="M11 1h2v19h-2z"/><ellipse cx="12" cy="21.5" rx="3" ry="1.5"/>') },
  { group: 'Beams', key: 'widebeam', name: 'Wide beam', svg: S('<path d="M10 1h4l9 19H1z" opacity=".45"/><ellipse cx="12" cy="21" rx="11" ry="2"/>') },
  { group: 'Beams', key: 'beamup', name: 'Up', svg: beams([[3.5, 3.5], [9.2, 9.2], [14.8, 14.8], [20.5, 20.5]]) },
  { group: 'Beams', key: 'beamsleft', name: 'Slant left', svg: beams([[8, 2.5], [12.5, 7], [17, 11.5], [21.5, 16]]) },
  { group: 'Beams', key: 'beamsright', name: 'Slant right', svg: beams([[2.5, 8], [7, 12.5], [11.5, 17], [16, 21.5]]) },
  { group: 'Beams', key: 'beamopen', name: 'Open fan', svg: beams([[6, 2], [10, 8.7], [14, 15.3], [18, 22]]) },
  { group: 'Beams', key: 'beamv', name: 'V', svg: beams([[11, 3], [13, 21]], false, 2) },
  { group: 'Beams', key: 'beamdouble', name: 'Double cross', svg: beams([[2.5, 9.5], [9.5, 2.5], [14.5, 21.5], [21.5, 14.5]], false, 1.2) },
  { group: 'Beams', key: 'beamwall', name: 'Beam wall', svg: beams(range(8).map((i) => [2 + i * 2.86, 2 + i * 2.86] as [number, number]), false, 0.6) },
  { group: 'Beams', key: 'fandown', name: 'Fan down', svg: beams([[12, 2.5], [12, 7.2], [12, 12], [12, 16.8], [12, 21.5]], true) },
  { group: 'Beams', key: 'fanindown', name: 'Fan in down', svg: beams([[2, 12], [7, 12], [12, 12], [17, 12], [22, 12]], true, 0.6) },
  { group: 'Beams', key: 'crossdown', name: 'Cross down', svg: beams([[3.5, 21], [20.5, 3]], true) },
  { group: 'Beams', key: 'beamdleft', name: 'Down left', svg: beams([[8, 2.5], [12.5, 7], [17, 11.5], [21.5, 16]], true) },
  { group: 'Beams', key: 'beamdright', name: 'Down right', svg: beams([[2.5, 8], [7, 12.5], [11.5, 17], [16, 21.5]], true) },
  { group: 'Beams', key: 'beamopendown', name: 'Open down', svg: beams([[6, 2], [10, 8.7], [14, 15.3], [18, 22]], true) },
  { group: 'Beams', key: 'beamupdown', name: 'Up and down', svg: S('<path d="M1 1h22v2H1zM1 21h22v2H1z"/><path d="M3 3.5h1.2l1.4 17H1.6zM12.8 3.5H14l1.4 17h-4zM8 20.5h1.2l1.4-17h-4zM18.8 20.5H20l1.4-17h-4z" opacity=".7"/>') },
  { group: 'Beams', key: 'beamsides', name: 'From the sides', svg: S('<path d="M1 1h2.5v22H1zM20.5 1H23v22h-2.5z"/><path d="M4 4.4 18 3v4L4 5.6zM4 14.4 18 13v4L4 15.6zM20 9.4 6 8v4l14-1.4zM20 19.4 6 18v4l14-1.4z" opacity=".7"/>') },
  { group: 'Beams', key: 'beampoint', name: 'One point', svg: L('M2 2 9.5 9.5M22 2l-7.5 7.5M2 22l7.5-7.5M22 22l-7.5-7.5', 2.2, ' opacity=".7"') + '<circle cx="12" cy="12" r="3.2"/>' },
  { group: 'Beams', key: 'beamburst', name: 'Burst', svg: S('<circle cx="12" cy="12" r="2.6"/>' + range(8).map((i) => `<path d="M11.3 8 10 .5h4L12.7 8z" opacity=".7" transform="rotate(${i * 45} 12 12)"/>`).join('')) },
  { group: 'Beams', key: 'beamsheet', name: 'Light sheet', svg: S('<circle cx="3.5" cy="12" r="2.5"/><path d="M6.5 11.3 23 3v18L6.5 12.7z" opacity=".35"/>' + '<path d="M6.5 11.3 23 3v1.8L7 11.8zM6.5 12.7 23 21v-1.8L7 12.2z"/>') },
  { group: 'Beams', key: 'beamgobo', name: 'Gobo beam', svg: S('<path d="M10 1h4l7 15H3z" opacity=".4"/>') + '<path fill-rule="evenodd" d="M1 19a11 4 0 1 0 22 0 11 4 0 1 0-22 0zM5 19a2 1.2 0 1 0 4 0 2 1.2 0 1 0-4 0zM15 19a2 1.2 0 1 0 4 0 2 1.2 0 1 0-4 0zM10 17.2a2 1 0 1 0 4 0 2 1 0 1 0-4 0zM10 20.9a2 1 0 1 0 4 0 2 1 0 1 0-4 0z"/>' },
  { group: 'Beams', key: 'litfront', name: 'Front light', svg: lit('<path d="M0 3.5 3.5 0 21 12 9 24z"/>') },
  { group: 'Beams', key: 'littop', name: 'Top light', svg: lit('<path d="M10 1h4l6 22H4z"/>') },
  { group: 'Beams', key: 'litside', name: 'Side light', svg: lit('<path d="M0 11v4l22 7.5v-17z"/>') },
  { group: 'Beams', key: 'litback', name: 'Back light', svg: lit(range(7).map((i) => `<path d="M11 10 9.8 0h4.4L13 10z" transform="rotate(${-90 + i * 30} 12 13)"/>`).join('')) },
  // ---- attributes
  { group: 'Attributes', key: 'dimmer', name: 'Dimmer', svg: H(C(12, 12, 10) + C(12, 12, 8)) + '<path d="M12 4a8 8 0 0 1 0 16z"/>' },
  { group: 'Attributes', key: 'shutter', name: 'Shutter', svg: S('<path d="M2 4h9v16H2z"/><path d="M13 4h9v16h-9z" opacity=".4"/>') },
  { group: 'Attributes', key: 'cmy', name: 'Colour mix', svg: S('<circle cx="12" cy="8" r="6" opacity=".6"/><circle cx="8" cy="15" r="6" opacity=".6"/><circle cx="16" cy="15" r="6" opacity=".6"/>') },
  { group: 'Attributes', key: 'colorwheel', name: 'Colour wheel', svg: range(6).map((i) => `<path d="M12 12 L${(12 + 10 * Math.cos(i * Math.PI / 3)).toFixed(2)} ${(12 + 10 * Math.sin(i * Math.PI / 3)).toFixed(2)} A10 10 0 0 1 ${(12 + 10 * Math.cos((i + 1) * Math.PI / 3)).toFixed(2)} ${(12 + 10 * Math.sin((i + 1) * Math.PI / 3)).toFixed(2)}z" opacity="${(0.35 + 0.13 * i).toFixed(2)}"/>`).join('') },
  { group: 'Attributes', key: 'gobo', name: 'Gobo', svg: S('<path fill-rule="evenodd" d="M12 2a10 10 0 1 1 0 20 10 10 0 0 1 0-20zm0 4a2 2 0 1 0 0 4 2 2 0 0 0 0-4zm-5 5a2 2 0 1 0 0 4 2 2 0 0 0 0-4zm10 0a2 2 0 1 0 0 4 2 2 0 0 0 0-4zm-5 5a2 2 0 1 0 0 4 2 2 0 0 0 0-4z"/>') },
  { group: 'Attributes', key: 'goborot', name: 'Gobo spin', svg: H(C(11, 13, 8) + C(11, 9.5, 1.6) + C(7.5, 13, 1.6) + C(14.5, 13, 1.6) + C(11, 16.5, 1.6)) + L('M15 2.5a10 10 0 0 1 6.5 7', 1.8) + '<path d="m23.5 8-1.3 4-3.2-2.8z"/>' },
  { group: 'Attributes', key: 'prism', name: 'Prism', svg: S('<path d="M12 3 20 18H4z"/><path d="M1 11.5h7.5v1.5H1z"/><path d="m15 11 8-4v1.6l-8 3.6zM15.3 12.4H23V14h-7.7zM15 14l8 2.5v1.6l-8-3z" opacity=".7"/>') },
  { group: 'Attributes', key: 'iris', name: 'Iris', svg: H(C(12, 12, 10) + C(12, 12, 3.5)) + L('M12 8.5 15 2.5M15.3 13 21.8 13M11 15.4 7.2 21M8.6 11 2.6 9.5', 1.2) },
  { group: 'Attributes', key: 'focus', name: 'Focus', svg: L('M3 8V3h5M16 3h5v5M21 16v5h-5M8 21H3v-5') + '<circle cx="12" cy="12" r="4"/>' },
  { group: 'Attributes', key: 'zoom', name: 'Zoom', svg: S('<path d="M10.5 1h3l2 21h-7z"/>') + L('M10 2 2 22M14 2l8 20', 1.5, ' stroke-dasharray="2 2"') },
  { group: 'Attributes', key: 'frost', name: 'Frost', svg: S('<circle cx="12" cy="12" r="3.5"/><circle cx="12" cy="12" r="6.5" opacity=".45"/><circle cx="12" cy="12" r="10" opacity=".22"/>') },
  { group: 'Attributes', key: 'pantilt', name: 'Pan / tilt', svg: S('<path d="m12 1 4 4.5h-3v5h5v-3l4.5 4.5L18 16.5v-3h-5v5h3L12 23l-4-4.5h3v-5H6v3L1.5 12 6 7.5v3h5v-5H8z"/>') },
  { group: 'Attributes', key: 'position', name: 'Position', svg: H(C(12, 12, 9) + C(12, 12, 7)) + '<circle cx="12" cy="12" r="2.5"/><path d="M11 0h2v6h-2zM11 18h2v6h-2zM0 11h6v2H0zM18 11h6v2h-6z"/>' },
  { group: 'Attributes', key: 'speed', name: 'Speed', svg: H('M12 4a10 10 0 0 1 10 10v3H2v-3A10 10 0 0 1 12 4zm0 2a8 8 0 0 0-8 8v1h16v-1a8 8 0 0 0-8-8z') + '<path d="m11 15 6-7 1.2 1-5.7 7.3z"/><circle cx="12" cy="15.3" r="1.8"/>' },
  // ---- effects
  { group: 'Effects', key: 'chase', name: 'Chase', svg: S(range(5).map((i) => `<circle cx="${3 + i * 4.5}" cy="12" r="2.2" opacity="${(1 - i * 0.2).toFixed(1)}"/>`).join('')) },
  { group: 'Effects', key: 'wave', name: 'Wave', svg: L('M1 12c3-9 5.5-9 7.5 0s4.5 9 7.5 0 4.5-9 7 0') },
  { group: 'Effects', key: 'rainbow', name: 'Rainbow', svg: range(4).map((i) => H(`M${1 + i * 2.5} 20a${11 - i * 2.5} ${11 - i * 2.5} 0 0 1 ${22 - i * 5} 0h-2.5a${8.5 - i * 2.5} ${8.5 - i * 2.5} 0 0 0 ${-(17 - i * 5)} 0z`, (1 - i * 0.2).toFixed(1))).join('') },
  { group: 'Effects', key: 'sparkle', name: 'Sparkle', svg: S('<path d="m8 2 1.6 4.4L14 8l-4.4 1.6L8 14l-1.6-4.4L2 8l4.4-1.6zM17 11l1.2 3.3 3.3 1.2-3.3 1.2L17 20l-1.2-3.3-3.3-1.2 3.3-1.2zM6.5 16.5l.8 2.2 2.2.8-2.2.8-.8 2.2-.8-2.2-2.2-.8 2.2-.8zM18.5 2l.6 1.9 1.9.6-1.9.6-.6 1.9-.6-1.9-1.9-.6 1.9-.6z"/>') },
  { group: 'Effects', key: 'flicker', name: 'Flicker', svg: S('<path d="M1 20V9h3v11zM6 20V4h3v16zM11 20v-8h3v8zM16 20V6h3v14zM21 20v-5h2v5z" opacity=".8"/>') },
  { group: 'Effects', key: 'fadein', name: 'Fade in', svg: S('<path d="M2 21 22 3v18z"/>') },
  { group: 'Effects', key: 'fadeout', name: 'Fade out', svg: S('<path d="M2 3l20 18H2z"/>') },
  { group: 'Effects', key: 'bump', name: 'Bump', svg: S('<path d="M1 21v-2h6V3h10v16h6v2z"/>') },
  { group: 'Effects', key: 'steps', name: 'Steps', svg: S('<path d="M1 22v-5h5.5v-5H12V7h5.5V2H23v20z"/>') },
  { group: 'Effects', key: 'pulse', name: 'Pulse', svg: L('M1 13h5l2.5-7 4 14 3-9 1.5 2H23') },
  { group: 'Effects', key: 'random', name: 'Random', svg: S('<rect x="2" y="2" width="20" height="20" rx="4" opacity=".35"/><circle cx="7" cy="7" r="2"/><circle cx="17" cy="7" r="2"/><circle cx="12" cy="12" r="2"/><circle cx="7" cy="17" r="2"/><circle cx="17" cy="17" r="2"/>') },
  { group: 'Attributes', key: 'shaper', name: 'Shapers', svg: H('M12 1a11 11 0 1 0 0 22 11 11 0 0 0 0-22zM7 8l11-1.5L17 17 6.5 16z') },
  { group: 'Effects', key: 'pingpong', name: 'Ping-pong', svg: S(range(4).map((i) => `<circle cx="${3.5 + i * 5.7}" cy="8" r="2.4" opacity="${[0.3, 0.5, 0.75, 1][i]}"/>`).join('') + '<path d="M1 17l4.5-3.5v2.5h13v-2.5L23 17l-4.5 3.5V18h-13v2.5z"/>') },
  { group: 'Effects', key: 'alternate', name: 'Alternate', svg: S(range(8).map((i) => { const a = (i % 4 + Math.floor(i / 4)) % 2; return `<circle cx="${3.4 + (i % 4) * 5.75}" cy="${i < 4 ? 7.5 : 16.5}" r="2.6"${a ? ' opacity=".3"' : ''}/>`; }).join('')) },
  { group: 'Effects', key: 'build', name: 'Build', svg: S('<path d="M1 21C12 21 19 14 20 3h3v18z"/>') },
  { group: 'Effects', key: 'wipe', name: 'Wipe', svg: S('<rect x="1" y="4" width="9" height="16"/><rect x="10" y="4" width="13" height="16" opacity=".28"/>' + '<path d="M12.5 10.5h4V7.5L21.5 12l-5 4.5v-3h-4z"/>') },
  // ---- moves: the path a beam takes
  { group: 'Moves', key: 'mvcircle', name: 'Circle move', svg: L('M19.5 8.5A8.5 8.5 0 1 0 20.5 12') + '<path d="M22.5 3.5v7.5L16 8.8z"/><circle cx="12" cy="12" r="2.2" opacity=".5"/>' },
  { group: 'Moves', key: 'mveight', name: 'Figure 8', svg: L('M12 12C9 7.5 7.5 6.5 5.8 6.5a5 5.5 0 0 0 0 11C7.5 17.5 9 16.5 12 12s4.5-5.5 6.2-5.5a5 5.5 0 0 1 0 11C16.5 17.5 15 16.5 12 12z', 2.2) },
  { group: 'Moves', key: 'mvpan', name: 'Pan sweep', svg: L('M4 9.5c4-4 12-4 16 0') + '<path d="M1 13.5 2 6l5.5 5zM23 13.5 22 6l-5.5 5z"/><path d="M10.5 21 12 10l1.5 11z" opacity=".5"/><circle cx="12" cy="20.5" r="2.5"/>' },
  { group: 'Moves', key: 'mvtilt', name: 'Tilt sweep', svg: L('M14.5 4c4 4 4 12 0 16') + '<path d="M10.5 1 18 2l-5 5.5zM10.5 23 18 22l-5-5.5z"/><path d="M3 10.5 14 12 3 13.5z" opacity=".5"/><circle cx="3.5" cy="12" r="2.5"/>' },
  { group: 'Moves', key: 'mvsquare', name: 'Square move', svg: L('M19 9V5H5v14h14v-3') + '<path d="M15 9h8l-4 6z"/>' },
  { group: 'Moves', key: 'mvtriangle', name: 'Triangle move', svg: L('M17 13 12 4 3 20h12') + '<path d="M14 16v8l7-4z"/>' },
  { group: 'Moves', key: 'mvspiral', name: 'Spiral', svg: L('M12 12c0-1.5 2.5-1.5 2.5.8 0 2.7-5.5 3-5.5-1C9 7 17.5 6.5 17.5 12.5c0 7-12 7.5-12.5-.5C5 4 15 1 20 6') },
  { group: 'Moves', key: 'mvzigzag', name: 'Zigzag', svg: L('M2 18 6.5 6 11 18 15.5 6 18.5 14') + '<path d="m15.5 14.5 6-2-.8 7z"/>' },
  { group: 'Moves', key: 'mvbounce', name: 'Bounce', svg: L('M1.5 20C2 10 7 10 8 20c1-7 5-7 6 0 .8-4 3.2-4 4 0', 2) + '<circle cx="20.5" cy="17.8" r="2.5"/>' },
  { group: 'Moves', key: 'mvscatter', name: 'Scatter', svg: L('M12 12 5 5M12 12l7-7M12 12l-7 7M12 12l7 7', 2) + '<path d="M2 2h6L2 8zM22 2v6l-6-6zM2 22v-6l6 6zM22 22h-6l6-6z"/>' },
  // ---- MAtricks
  // MAtricks wings: a ramp like a fan over the fixtures, the mirrored wing in half tone.
  { group: 'MAtricks', key: 'wings', name: 'Wings', svg: S('<path d="M1 20h10.6V4z"/><path d="M12.4 4v16H23z" opacity=".5"/>') },
  { group: 'MAtricks', key: 'wingsin', name: 'To centre', svg: S('<path d="M11 3h2v18h-2z"/><path d="M1 10.5h3.5v-4L10 12l-5.5 5.5v-4H1z"/><path d="M23 10.5h-3.5v-4L14 12l5.5 5.5v-4H23z" opacity=".5"/>') },
  { group: 'MAtricks', key: 'wingsout', name: 'From centre', svg: S('<path d="M11 3h2v18h-2z"/><path d="M10 10.5H6.5v-4L1 12l5.5 5.5v-4H10z"/><path d="M14 10.5h3.5v-4L23 12l-5.5 5.5v-4H14z" opacity=".5"/>') },
  // MAtricks blocks and groups: one bar per fixture, the fixtures that repeat a value in half tone.
  { group: 'MAtricks', key: 'blocks', name: 'Blocks', svg: bars([6, 6, 11, 11, 16, 16], (i) => i % 2 > 0, 2) },
  { group: 'MAtricks', key: 'groups', name: 'Groups', svg: bars([6, 11, 16, 6, 11, 16], (i) => i >= 3, 3) },
  // Width folds the selection into rows, Shift moves every value on (the last one wraps round), Shuffle mixes the order.
  { group: 'MAtricks', key: 'mawidth', name: 'Width', svg: S('<path d="M1 4.5 5.5 1v2.5h13V1L23 4.5 18.5 8V5.5h-13V8z"/>' + range(8).map((i) => `<rect x="${1 + (i % 4) * 5.8}" y="${i < 4 ? 10 : 15.8}" width="4.6" height="4.6"${i < 4 ? '' : ' opacity=".5"'}/>`).join('')) },
  { group: 'MAtricks', key: 'mashift', name: 'Shift', svg: S('<path d="M5 3h9V.5L19.5 4.25 14 8V5.5H5z"/>' + [10.5, 3, 5.5, 8].map((h, i) => `<rect x="${1 + i * 5.8}" y="${20.5 - h}" width="4.6" height="${h}"${i ? '' : ' opacity=".5"'}/>`).join('')) },
  { group: 'MAtricks', key: 'mashuffle', name: 'Shuffle', svg: L('M1.5 17.5h3.5c5 0 8-11 13-11', 2.4) + S('<g opacity=".5">' + L('M1.5 6.5h3.5c5 0 8 11 13 11', 2.4) + '<path d="M17 13.5v8l6-4z"/></g><path d="M17 2.5v8l6-4z"/>') },
  // MAtricks times: a row per fixture. Fades start together and get longer, delays start later and later.
  { group: 'MAtricks', key: 'fadespread', name: 'Fade', svg: S('<path d="M1 8.5 9 3.5v5zM1 14.5l14-5v5zM1 20.5l22-5v5z"/>') },
  { group: 'MAtricks', key: 'delayspread', name: 'Delay', svg: S('<path d="M1 6h9v4H1zM7.5 11.2h9v4h-9zM14 16.4h9v4h-9z"/><path d="M1 12.4h5.5V14H1zM1 17.6h12v1.6H1z" opacity=".5"/>') },
  { group: 'MAtricks', key: 'speedspread', name: 'Speed', svg: S(range(6).map((i) => { const row = i < 1 ? 0 : i < 3 ? 1 : 2, n = i - [0, 1, 3][row]; return `<path d="M${2 + n * 7} ${2.5 + row * 6.3}v5.2l6-2.6z"/>`; }).join('')) },
  { group: 'MAtricks', key: 'phasespread', name: 'Phase', svg: `<g opacity=".5">${L('M7 12c2-9 4.5-9 6.5 0s4.5 9 6.5 0c.8-3.5 1.6-5.5 2.5-6.3', 2.2)}</g>` + L('M1.5 12c2-9 4.5-9 6.5 0s4.5 9 6.5 0 4.5-9 6.5 0', 2.2) },
  // ---- align (the MA3 Align modes) and selections
  { group: 'Align & select', key: 'alignfan', name: 'Align fan', svg: align([-9, -5, 1, 5, 9], 12) },
  { group: 'Align & select', key: 'alignup', name: 'Align up', svg: align([2, 5, 9, 12.5, 16]) },
  { group: 'Align & select', key: 'aligndown', name: 'Align down', svg: align([16, 12.5, 9, 5, 2]) },
  { group: 'Align & select', key: 'alignedges', name: 'Align edges', svg: align([16, 9, 2, 9, 16]) },
  { group: 'Align & select', key: 'aligncentre', name: 'Align centre', svg: align([2, 9, 16, 9, 2]) },
  { group: 'Align & select', key: 'selall', name: 'All', svg: pick(() => true) },
  { group: 'Align & select', key: 'selnone', name: 'None picked', svg: pick(() => false) },
  { group: 'Align & select', key: 'selodd', name: 'Odd', svg: pick((x) => x % 2 === 0) },
  { group: 'Align & select', key: 'seleven', name: 'Even', svg: pick((x) => x % 2 === 1) },
  { group: 'Align & select', key: 'selleft', name: 'Left half', svg: pick((x) => x < 2) },
  { group: 'Align & select', key: 'selright', name: 'Right half', svg: pick((x) => x > 1) },
  { group: 'Align & select', key: 'selinner', name: 'Inner', svg: pick((x) => x === 1 || x === 2) },
  { group: 'Align & select', key: 'selouter', name: 'Outer', svg: pick((x) => x === 0 || x === 3) },
  { group: 'Align & select', key: 'selfront', name: 'Front row', svg: pick((_, y) => y === 2) },
  { group: 'Align & select', key: 'selback', name: 'Back row', svg: pick((_, y) => y === 0) },
  { group: 'Align & select', key: 'selchecker', name: 'Every other', svg: pick((x, y) => (x + y) % 2 === 0) },
  { group: 'Align & select', key: 'selrandom', name: 'Random pick', svg: pick((x, y) => [0, 3, 5, 6, 11].includes(y * 4 + x)) },
  // ---- atmosphere
  { group: 'Atmosphere', key: 'haze', name: 'Haze', svg: S('<path d="M7 18a5 5 0 0 1-.6-10A6 6 0 0 1 18 9a4.5 4.5 0 0 1-.5 9z"/>') },
  { group: 'Atmosphere', key: 'hazer', name: 'Hazer', svg: S('<rect x="1" y="14" width="10" height="8" rx="1"/><path d="M11 16h2v3h-2z"/><path d="M15 17.5a3 3 0 0 1 3-5 3.5 3.5 0 0 1 5 3.5 2.5 2.5 0 0 1-2 3h-5a1.5 1.5 0 0 1-1-1.5zM9 9.5a3 3 0 0 1 4-4 4 4 0 0 1 7 2 2 2 0 0 1-1 4H11a2 2 0 0 1-2-2z" opacity=".5"/>') },
  { group: 'Atmosphere', key: 'lowfog', name: 'Low fog', svg: S('<rect x="1" y="9" width="7" height="6" rx="1"/><path d="M1 17h22c0 3-3 4-6 4H6c-3 0-5-1.5-5-4zM8 13.5c3-1 6-1 9 0s5 1.5 6 3.5H8z" opacity=".5"/>') },
  { group: 'Atmosphere', key: 'spark', name: 'Cold spark', svg: S('<rect x="6" y="18" width="12" height="5" rx="1"/>') + L('M12 16V2M9 15.5 6 4.5M15 15.5l3-11M7.5 16 2 9M16.5 16 22 9', 1.4, ' stroke-dasharray="1.6 1.8"') },
  { group: 'Atmosphere', key: 'fire', name: 'Fire', svg: S('<path d="M12 2c1 4 6 6.5 6 12a6 6 0 0 1-12 0c0-3 1.5-4.5 3-6 0 2 1 3 2 3-1-3 0-6 1-9z"/>') },
  { group: 'Atmosphere', key: 'confetti', name: 'Confetti', svg: S('<path d="M2 22 7 8l9 9z"/><path d="M14 2h2v3h-2zM19 6l1.5 1.5-2 2L17 8zM20 13h3v2h-3zM10.5 5.5l2 .5-.5 2-2-.5zM16.5 10.5l1.5.5-.5 1.5-1.5-.5z" opacity=".75"/>') },
  { group: 'Atmosphere', key: 'drop', name: 'Drop', svg: S('<path d="M12 2s7 8 7 13a7 7 0 0 1-14 0c0-5 7-13 7-13z"/>') },
  { group: 'Atmosphere', key: 'snow', name: 'Snow', svg: S('<g stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M12 2v20M3.3 7l17.4 10M3.3 17 20.7 7"/></g>') },
  { group: 'Atmosphere', key: 'sun', name: 'Sun', svg: S('<circle cx="12" cy="12" r="5"/><g stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M12 1.5v3M12 19.5v3M1.5 12h3M19.5 12h3M4.6 4.6l2.1 2.1M17.3 17.3l2.1 2.1M4.6 19.4l2.1-2.1M17.3 6.7l2.1-2.1"/></g>') },
  { group: 'Atmosphere', key: 'moon', name: 'Moon', svg: S('<path d="M15 2a10 10 0 1 0 7 15A8 8 0 0 1 15 2z"/>') },
  { group: 'Atmosphere', key: 'star', name: 'Star', svg: S('<path d="m12 2 3 6.5 7 .8-5.2 4.8 1.4 7L12 17.6 5.8 21l1.4-7L2 9.3l7-.8z"/>') },
  { group: 'Show', key: 'heart', name: 'Heart', svg: S('<path d="M12 21S2 14.5 2 8a5 5 0 0 1 10-1 5 5 0 0 1 10 1c0 6.5-10 13-10 13z"/>') },
  { group: 'Show', key: 'note', name: 'Music', svg: S('<path d="M9 3v12.3A3.5 3.5 0 1 0 11 18V8l9-2v7.3A3.5 3.5 0 1 0 22 16V1z"/>') },
  { group: 'Show', key: 'mic', name: 'Mic', svg: S('<rect x="8" y="2" width="8" height="13" rx="4"/><path d="M5 11h2a5 5 0 0 0 10 0h2a7 7 0 0 1-6 6.9V21h3v2H8v-2h3v-3.1A7 7 0 0 1 5 11z"/>') },
  { group: 'Show', key: 'person', name: 'Person', svg: S('<circle cx="12" cy="6" r="4"/><path d="M4 22a8 8 0 0 1 16 0z"/>') },
  { group: 'Show', key: 'people', name: 'People', svg: S('<circle cx="8" cy="7" r="3.5"/><circle cx="17" cy="8" r="3"/><path d="M1 21a7 7 0 0 1 14 0zM14.5 21a6.5 6.5 0 0 0-1.6-4.3A5.5 5.5 0 0 1 23 20v1z"/>') },
  { group: 'Show', key: 'eye', name: 'Eye', svg: S('<path fill-rule="evenodd" d="M12 5c5.5 0 9.5 4.5 11 7-1.5 2.5-5.5 7-11 7S2.5 14.5 1 12c1.5-2.5 5.5-7 11-7zm0 3.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7z"/>') },
  { group: 'Show', key: 'clock', name: 'Clock', svg: S('<path fill-rule="evenodd" d="M12 2a10 10 0 1 1 0 20 10 10 0 0 1 0-20zm-1 4v7l5 3 1-1.6-4-2.4V6z"/>') },
  { group: 'Show', key: 'video', name: 'Video', svg: S('<rect x="1" y="6" width="15" height="12" rx="2"/><path d="m17 10 6-3.5v11L17 14z"/>') },
  { group: 'Signs & shapes', key: 'warning', name: 'Warning', svg: S('<path fill-rule="evenodd" d="M12 2 23 21H1zm-1 6v7h2V8zm0 9v2h2v-2z"/>') },
  { group: 'Signs & shapes', key: 'stop', name: 'Stop', svg: S('<path d="M7.8 2h8.4L22 7.8v8.4L16.2 22H7.8L2 16.2V7.8z"/>') },
  { group: 'Signs & shapes', key: 'play', name: 'Play', svg: S('<path d="M6 3v18l15-9z"/>') },
  { group: 'Signs & shapes', key: 'pause', name: 'Pause', svg: S('<rect x="5" y="3" width="5" height="18"/><rect x="14" y="3" width="5" height="18"/>') },
  { group: 'Signs & shapes', key: 'check', name: 'Check', svg: S('<path d="M9 16.2 4.8 12l-1.4 1.4L9 19 21 7l-1.4-1.4z" stroke="currentColor" stroke-width="1.5"/>') },
  { group: 'Signs & shapes', key: 'cross', name: 'Cross', svg: S('<path d="M5 3.6 12 10.6l7-7L20.4 5l-7 7 7 7-1.4 1.4-7-7-7 7L3.6 19l7-7-7-7z"/>') },
  { group: 'Signs & shapes', key: 'up', name: 'Up', svg: S('<path d="M12 3 3 13h6v8h6v-8h6z"/>') },
  { group: 'Signs & shapes', key: 'down', name: 'Down', svg: S('<path d="M12 21 3 11h6V3h6v8h6z"/>') },
  { group: 'Signs & shapes', key: 'left', name: 'Left', svg: S('<path d="M3 12 13 3v6h8v6h-8v6z"/>') },
  { group: 'Signs & shapes', key: 'right', name: 'Right', svg: S('<path d="M21 12 11 3v6H3v6h8v6z"/>') },
  { group: 'Signs & shapes', key: 'circle', name: 'Circle', svg: S('<circle cx="12" cy="12" r="10"/>') },
  { group: 'Signs & shapes', key: 'ring', name: 'Ring', svg: S('<path fill-rule="evenodd" d="M12 2a10 10 0 1 1 0 20 10 10 0 0 1 0-20zm0 4a6 6 0 1 0 0 12 6 6 0 0 0 0-12z"/>') },
  { group: 'Signs & shapes', key: 'square', name: 'Square', svg: S('<rect x="3" y="3" width="18" height="18"/>') },
  { group: 'Signs & shapes', key: 'triangle', name: 'Triangle', svg: S('<path d="M12 2 23 21H1z"/>') },
  { group: 'Signs & shapes', key: 'diamond', name: 'Diamond', svg: S('<path d="m12 1 11 11-11 11L1 12z"/>') },
  { group: 'Signs & shapes', key: 'stripes', name: 'Stripes', svg: S('<path d="M0 0h3v24H0zM6 0h3v24H6zM12 0h3v24h-3zM18 0h3v24h-3z"/>') },
  { group: 'Signs & shapes', key: 'checker', name: 'Checker', svg: S('<path d="M0 0h6v6H0zM12 0h6v6h-6zM6 6h6v6H6zM18 6h6v6h-6zM0 12h6v6H0zM12 12h6v6h-6zM6 18h6v6H6zM18 18h6v6h-6z"/>') },
];

/** Material Design Icons, by group: [mdi name, Pult name]. */
const MORE: [SymbolGroup, string, string][] = [
  ['Fixtures', 'spotlight', 'Spotlight'], ['Fixtures', 'spotlight-beam', 'Spot beam'], ['Fixtures', 'track-light', 'Track light'],
  ['Fixtures', 'light-flood-down', 'Flood down'], ['Fixtures', 'light-flood-up', 'Flood up'], ['Fixtures', 'string-lights', 'String lights'],
  ['Fixtures', 'led-strip-variant', 'LED strip'], ['Fixtures', 'lightbulb-on', 'Bulb on'], ['Fixtures', 'ceiling-light', 'Pendant'],
  ['Fixtures', 'globe-light', 'Globe'], ['Fixtures', 'lava-lamp', 'Lava lamp'], ['Fixtures', 'floor-lamp-torchiere', 'Floor lamp'],
  ['Fixtures', 'desk-lamp', 'Desk lamp'], ['Fixtures', 'flashlight', 'Torch'], ['Fixtures', 'lighthouse-on', 'Lighthouse'], ['Fixtures', 'fan', 'Fan'],
  ['Attributes', 'palette', 'Palette'], ['Attributes', 'eyedropper', 'Pick colour'], ['Attributes', 'invert-colors', 'Invert'],
  ['Attributes', 'gradient-horizontal', 'Gradient'], ['Attributes', 'contrast-circle', 'Contrast'], ['Attributes', 'brightness-6', 'Brightness'],
  ['Attributes', 'camera-iris', 'Aperture'], ['Attributes', 'blur', 'Blur'], ['Attributes', 'rotate-3d-variant', 'Rotate'], ['Attributes', 'knob', 'Knob'],
  ['Attributes', 'tune-vertical', 'Faders'],
  ['Effects', 'sine-wave', 'Sine'], ['Effects', 'square-wave', 'Square wave'], ['Effects', 'sawtooth-wave', 'Saw'], ['Effects', 'triangle-wave', 'Triangle wave'],
  ['Effects', 'sync', 'Loop'], ['Effects', 'motion-play', 'Motion'], ['Effects', 'lightning-bolt', 'Flash'], ['Effects', 'firework', 'Firework'], ['Effects', 'timer-sand', 'Hourglass'],
  ['Atmosphere', 'smoke', 'Smoke'], ['Atmosphere', 'weather-fog', 'Fog'], ['Atmosphere', 'weather-hazy', 'Hazy'], ['Atmosphere', 'weather-lightning', 'Storm'],
  ['Atmosphere', 'weather-snowy-heavy', 'Snowfall'], ['Atmosphere', 'snowflake', 'Snowflake'], ['Atmosphere', 'weather-night', 'Night'],
  ['Atmosphere', 'weather-sunset', 'Sunset'], ['Atmosphere', 'weather-windy', 'Wind'], ['Atmosphere', 'water', 'Water'], ['Atmosphere', 'candle', 'Candle'],
  ['Atmosphere', 'party-popper', 'Party'],
  ['Show', 'theater', 'Stage'], ['Show', 'drama-masks', 'Theatre'], ['Show', 'projector', 'Projector'], ['Show', 'movie-roll', 'Film'], ['Show', 'ticket', 'Ticket'],
  ['Show', 'music', 'Notes'], ['Show', 'guitar-electric', 'Guitar'], ['Show', 'piano', 'Piano'], ['Show', 'microphone-variant', 'Vocal'], ['Show', 'headphones', 'Headphones'],
  ['Show', 'speaker', 'Speaker'], ['Show', 'metronome', 'Metronome'], ['Show', 'record-player', 'DJ'], ['Show', 'disc-player', 'Disc'],
  ['Show', 'dance-ballroom', 'Dance'], ['Show', 'human-female-dance', 'Dancer'], ['Show', 'account-group', 'Group'], ['Show', 'human-greeting', 'Host'],
  ['Show', 'hand-wave', 'Wave hand'], ['Show', 'heart-pulse', 'Heartbeat'],
  ['More', 'crown', 'Crown'], ['More', 'skull', 'Skull'], ['More', 'ghost', 'Ghost'], ['More', 'rocket-launch', 'Rocket'], ['More', 'balloon', 'Balloon'],
  ['More', 'glass-cocktail', 'Cocktail'], ['More', 'beer', 'Beer'], ['More', 'pine-tree', 'Tree'], ['More', 'flower', 'Flower'], ['More', 'emoticon-happy', 'Smile'],
  ['More', 'home', 'Home'], ['More', 'fire-circle', 'Fire ring'], ['More', 'cloud', 'Cloud'], ['More', 'lightning-bolt-circle', 'Bolt'], ['More', 'pan', 'Move'],
  ['More', 'image-filter-center-focus', 'Target'],
  ['Playback', 'skip-next', 'Next'],
  ['Playback', 'skip-previous', 'Previous'],
  ['Playback', 'fast-forward', 'Fast forward'],
  ['Playback', 'rewind', 'Rewind'],
  ['Playback', 'power', 'Power'],
  ['Playback', 'toggle-switch', 'Toggle'],
  ['Playback', 'lightbulb-off', 'Blackout'],
  ['Playback', 'flash-off', 'No flash'],
  ['Playback', 'repeat', 'Repeat'],
  ['Playback', 'record', 'Record'],
  ['Playback', 'undo', 'Undo'],
  ['Playback', 'swap-horizontal', 'Swap'],
  ['Playback', 'gesture-tap', 'Tap'],
  ['Playback', 'eraser', 'Clear'],
  ['Playback', 'content-save', 'Save'],
  ['Playback', 'lock', 'Lock'],
  ['Playback', 'lock-open-variant', 'Unlock'],
  ['Playback', 'volume-high', 'Loud'],
  ['Playback', 'volume-off', 'Mute'],
  ['Attributes', 'white-balance-incandescent', 'Warm white'],
  ['Attributes', 'white-balance-sunny', 'Cold white'],
  ['Attributes', 'eye-off', 'Closed'],
  ['Show', 'hand-clap', 'Clap'],
  ['Show', 'music-clef-treble', 'Clef'],
  ['Show', 'saxophone', 'Saxophone'],
  ['Show', 'trumpet', 'Trumpet'],
  ['Show', 'violin', 'Violin'],
  ['Show', 'bullhorn', 'Announce'],
  ['Show', 'podium', 'Podium'],
  ['Show', 'presentation', 'Talk'],
  ['Show', 'curtains', 'Curtain'],
  ['Show', 'camera', 'Photo'],
  ['Show', 'television', 'Screen'],
  ['Show', 'silverware-fork-knife', 'Dinner'],
  ['Show', 'coffee', 'Break'],
  ['Show', 'door-open', 'Doors'],
  ['More', 'cake-variant', 'Cake'],
  ['More', 'ring', 'Wedding'],
  ['More', 'pumpkin', 'Pumpkin'],
  ['More', 'bat', 'Bat'],
  ['More', 'peace', 'Peace'],
  ['More', 'bomb', 'Bomb'],
  ['More', 'city', 'City'],
  ['More', 'flag-variant', 'Flag'],
  ['More', 'flag-checkered', 'Finish'],
];
const MDI: Record<string, string> = { 'spotlight': mdiSpotlight, 'spotlight-beam': mdiSpotlightBeam, 'track-light': mdiTrackLight, 'light-flood-down': mdiLightFloodDown, 'light-flood-up': mdiLightFloodUp, 'string-lights': mdiStringLights, 'led-strip-variant': mdiLedStripVariant, 'lightbulb-on': mdiLightbulbOn, 'ceiling-light': mdiCeilingLight, 'globe-light': mdiGlobeLight, 'lava-lamp': mdiLavaLamp, 'floor-lamp-torchiere': mdiFloorLampTorchiere, 'desk-lamp': mdiDeskLamp, 'flashlight': mdiFlashlight, 'lighthouse-on': mdiLighthouseOn, 'fan': mdiFan, 'palette': mdiPalette, 'eyedropper': mdiEyedropper, 'invert-colors': mdiInvertColors, 'gradient-horizontal': mdiGradientHorizontal, 'contrast-circle': mdiContrastCircle, 'brightness-6': mdiBrightness6, 'camera-iris': mdiCameraIris, 'blur': mdiBlur, 'rotate-3d-variant': mdiRotate3dVariant, 'knob': mdiKnob, 'tune-vertical': mdiTuneVertical, 'sine-wave': mdiSineWave, 'square-wave': mdiSquareWave, 'sawtooth-wave': mdiSawtoothWave, 'triangle-wave': mdiTriangleWave, 'sync': mdiSync, 'motion-play': mdiMotionPlay, 'lightning-bolt': mdiLightningBolt, 'firework': mdiFirework, 'timer-sand': mdiTimerSand, 'smoke': mdiSmoke, 'weather-fog': mdiWeatherFog, 'weather-hazy': mdiWeatherHazy, 'weather-lightning': mdiWeatherLightning, 'weather-snowy-heavy': mdiWeatherSnowyHeavy, 'snowflake': mdiSnowflake, 'weather-night': mdiWeatherNight, 'weather-sunset': mdiWeatherSunset, 'weather-windy': mdiWeatherWindy, 'water': mdiWater, 'candle': mdiCandle, 'party-popper': mdiPartyPopper, 'theater': mdiTheater, 'drama-masks': mdiDramaMasks, 'projector': mdiProjector, 'movie-roll': mdiMovieRoll, 'ticket': mdiTicket, 'music': mdiMusic, 'guitar-electric': mdiGuitarElectric, 'piano': mdiPiano, 'microphone-variant': mdiMicrophoneVariant, 'headphones': mdiHeadphones, 'speaker': mdiSpeaker, 'metronome': mdiMetronome, 'record-player': mdiRecordPlayer, 'disc-player': mdiDiscPlayer, 'dance-ballroom': mdiDanceBallroom, 'human-female-dance': mdiHumanFemaleDance, 'account-group': mdiAccountGroup, 'human-greeting': mdiHumanGreeting, 'hand-wave': mdiHandWave, 'heart-pulse': mdiHeartPulse, 'crown': mdiCrown, 'skull': mdiSkull, 'ghost': mdiGhost, 'rocket-launch': mdiRocketLaunch, 'balloon': mdiBalloon, 'glass-cocktail': mdiGlassCocktail, 'beer': mdiBeer, 'pine-tree': mdiPineTree, 'flower': mdiFlower, 'emoticon-happy': mdiEmoticonHappy, 'home': mdiHome, 'fire-circle': mdiFireCircle, 'cloud': mdiCloud, 'lightning-bolt-circle': mdiLightningBoltCircle, 'pan': mdiPan, 'image-filter-center-focus': mdiImageFilterCenterFocus, 'skip-next': mdiSkipNext, 'skip-previous': mdiSkipPrevious, 'fast-forward': mdiFastForward, 'rewind': mdiRewind, 'power': mdiPower, 'toggle-switch': mdiToggleSwitch, 'lightbulb-off': mdiLightbulbOff, 'flash-off': mdiFlashOff, 'repeat': mdiRepeat, 'record': mdiRecord, 'undo': mdiUndo, 'swap-horizontal': mdiSwapHorizontal, 'gesture-tap': mdiGestureTap, 'eraser': mdiEraser, 'content-save': mdiContentSave, 'lock': mdiLock, 'lock-open-variant': mdiLockOpenVariant, 'volume-high': mdiVolumeHigh, 'volume-off': mdiVolumeOff, 'white-balance-incandescent': mdiWhiteBalanceIncandescent, 'white-balance-sunny': mdiWhiteBalanceSunny, 'eye-off': mdiEyeOff, 'hand-clap': mdiHandClap, 'music-clef-treble': mdiMusicClefTreble, 'saxophone': mdiSaxophone, 'trumpet': mdiTrumpet, 'violin': mdiViolin, 'bullhorn': mdiBullhorn, 'podium': mdiPodium, 'presentation': mdiPresentation, 'curtains': mdiCurtains, 'camera': mdiCamera, 'television': mdiTelevision, 'silverware-fork-knife': mdiSilverwareForkKnife, 'coffee': mdiCoffee, 'door-open': mdiDoorOpen, 'cake-variant': mdiCakeVariant, 'ring': mdiRing, 'pumpkin': mdiPumpkin, 'bat': mdiBat, 'peace': mdiPeace, 'bomb': mdiBomb, 'city': mdiCity, 'flag-variant': mdiFlagVariant, 'flag-checkered': mdiFlagCheckered };
const mdiPath = (name: string) => MDI[name];

export const SYMBOLS: Symbol[] = [
  ...OWN,
  ...MORE.filter(([, n]) => mdiPath(n)).map(([group, n, name]) => ({ group, key: `mdi-${n}`, name, svg: `<path d="${mdiPath(n)}"/>` })),
].sort((a, b) => SYMBOL_GROUPS.indexOf(a.group) - SYMBOL_GROUPS.indexOf(b.group));
