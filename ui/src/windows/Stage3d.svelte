<script lang="ts">
  // MA3 3D Viewer: the rig in 3D, live. Tap selects a fixture, drag moves the
  // view (Lasso on: selects). Setup (MA3 Setup) places the selected fixtures
  // by dragging or typing, and adds floors and boxes. The live picture only
  // reads the DMX that goes out, and is drawn in a worker, which gets every
  // frame itself (lib/stage3d/feed.ts), so it can't hold up faders or the output.
  import { clearCloses } from '../lib/popups.svelte';
  import { onDestroy, untrack } from 'svelte';
  import { engine, socketUrl } from '../lib/engine.svelte';
  import { scrollbar } from '../lib/scrollbar';
  import { startDrag } from '../lib/drag';
  import { ui } from '../lib/ui.svelte';
  import { rights } from '../lib/rights.svelte';
  import { screens } from '../lib/screen.svelte';
  import { calc } from '../lib/calc.svelte';
  import SavedSettings from '../components/SavedSettings.svelte';
  import { findSaved, withSaved, withoutSaved } from '../lib/saved';
  import PickDropdown from '../components/PickDropdown.svelte';
  import { patchDraft } from '../lib/patchDraft.svelte';
  import { cellsContext, layoutPx } from '../lib/winSize';
  import type { WindowSettings } from '../lib/layout';
  import type { Command, Fixture, StageObject } from '../lib/types';
  import { Draw } from '../lib/stage3d/draw';
  import { goboPixels } from '../lib/stage3d/gobo';
  import { add, arranged, evenly, facing, frame, hitBox, newRow, onPlane, project, rayAt, snapped, thru, toShow, toView, turned, type Arrangement, type Camera, type Plane, type V3 } from '../lib/stage3d/geo';
  import { Rig, guessLook, pictureList, rigOf, type Place } from '../lib/stage3d/rig';
  import { tell, type FromStage, type ToStage } from '../lib/stage3d/worker';
  import { lastView } from '../lib/stage3d/lastView';
  import Icon from '../components/Icon.svelte';
  let { id, settings }: { id: string; settings: WindowSettings } = $props();

  const show = $derived(engine.show);
  const selection = $derived([...new Set((engine.snap?.state.programmer.selection ?? []).map((f) => parseInt(String(f))))]);
  const selKey = $derived(selection.join());
  let error = $state('');
  /** Someone can see the picture. */
  let looking = $state(true);
  let post = $state.raw<((m: ToStage, t?: Transferable[]) => void) | null>(null);
  /** The picture; and the whole window, which the layout goes by (the picture shrinks when Setup's fields come up). */
  let W = $state(0), H = $state(0), winW = $state(0), winH = $state(0);
  const cells = cellsContext();
  const L = $derived(layoutPx(cells, winW, winH));
  /** Setup's fields beside the picture, or under it when the window is narrow. */
  const beside = $derived(L.w >= 470);
  const roomy = $derived(L.w >= 230 && L.h >= 180);

  // ---- The picture
  const inWorker = 'transferControlToOffscreen' in HTMLCanvasElement.prototype;
  function stage(canvas: HTMLCanvasElement) {
    let stop: () => void, send: (m: ToStage, t?: Transferable[]) => void;
    if (inWorker) {
      const w = new Worker(new URL('../lib/stage3d/worker.ts', import.meta.url), { type: 'module' });
      w.onmessage = (e: MessageEvent<FromStage>) => { error = e.data.error; };
      w.onerror = (e) => { error = e.message || 'the drawing stopped'; };
      send = (m, t = []) => w.postMessage(m, t);
      const off = canvas.transferControlToOffscreen();
      send({ canvas: off }, [off]);
      stop = () => w.terminate();
    } else {
      const rig = new Rig();
      try {
        const d = new Draw(canvas, rig);
        send = (m) => tell(d, rig, m);
        stop = () => d.stop();
      } catch (e) { error = (e as Error).message; return; }
    }
    post = send;
    const size = new ResizeObserver(() => {
      const r = Math.min(devicePixelRatio, 2);
      send({ size: [canvas.clientWidth * r, canvas.clientHeight * r] });
    });
    size.observe(canvas);
    // Draw only while someone can see it.
    let shown = true;
    const look = () => { looking = shown && !document.hidden; };
    const seen = new IntersectionObserver((es) => { shown = es[es.length - 1].isIntersecting; look(); });
    seen.observe(canvas);
    document.addEventListener('visibilitychange', look);
    return () => { size.disconnect(); seen.disconnect(); document.removeEventListener('visibilitychange', look); post = null; stop(); };
  }

  $effect(() => { post?.({ cap: Number(settings.fps ?? 0) }); });
  // MA3 Rendering: Beam, Spot and Ambient (defaults as in registry.ts).
  const part = (v: unknown, otherwise: number) => Number(v ?? otherwise) / 100;
  const light = $derived({ beam: part(settings.beam, 100), spot: part(settings.spot, 100), room: part(settings.ambient, 30) * 10 });
  $effect(() => { post?.({ light: { ...light } }); });
  $effect(() => { post?.({ grid: settings.grid === true }); });
  const lines = $derived((settings.lines ?? 'off') as Rig['lines']);
  $effect(() => { post?.({ lines }); });
  // MA3 Follow Preview: in Blind or Preview the window shows that instead of the stage.
  const previewing = $derived(!!engine.snap?.blind_dmx);
  const preview = $derived(settings.preview === true);
  let sentFixtures = '';
  $effect(() => {
    if (!post || !show) return;
    // Fixtures an arrangement is about to put on the stage show already.
    const fresh = new Set(arriving.split(',').map(Number));
    const fixtures = rigOf(arriving ? { ...show, fixtures: show.fixtures.map((f) => (fresh.has(Number(f.id)) ? { ...f, position: [0, 0, 4] as V3 } : f)) } : show), key = JSON.stringify(fixtures);
    if (key === sentFixtures) return;
    sentFixtures = key;
    post({ fixtures });
    for (const f of fixtures) void realBody(f.body, post);
    for (const p of pictureList()) void gobo(p.key, p.url, post);
  });
  const drawn = new Set<string>();
  async function gobo(key: string, url: string, send: NonNullable<typeof post>) {
    if (drawn.has(key)) return;
    drawn.add(key);
    const pixels = await goboPixels(url);
    if (pixels && post === send) send({ gobo: key, pixels }, [pixels.buffer as ArrayBuffer]);
  }
  /** The parts from the type's GDTF file; types without one keep a simple shape. */
  const asked = new Set<string>();
  async function realBody(key: string, send: NonNullable<typeof post>) {
    if (asked.has(key)) return;
    asked.add(key);
    try {
      const [type, mode] = JSON.parse(key) as [string, string];
      const r = await fetch(`/fixture-body?${new URLSearchParams({ id: type, mode })}`);
      if (!r.ok || !r.headers.get('content-type')?.includes('octet-stream')) return;
      const data = await r.arrayBuffer();
      if (post === send) send({ body: key, data }, [data]);
    } catch { asked.delete(key); }
  }
  $effect(() => { post?.({ selected: selKey ? selKey.split(',').map(Number) : [] }); });
  $effect(() => { post?.({ visible: looking }); });
  $effect(() => { post?.({ feed: looking && !(preview && previewing) ? socketUrl('/frames') : null }); });
  const sentDmx = new Map<string, number[]>();
  $effect(() => {
    const dmx = preview && engine.snap?.blind_dmx;
    if (!post) return;
    if (!dmx) { sentDmx.clear(); return; }
    const news: [number, Uint8Array][] = [];
    for (const [u, b] of Object.entries(dmx)) {
      const was = sentDmx.get(u);
      if (was && was.every((v, i) => v === b[i])) continue;
      sentDmx.set(u, b);
      news.push([Number(u), Uint8Array.from(b)]);
    }
    if (news.length) post({ dmx: news });
  });

  // ---- What stands where. While something moves, and until the engine's show has it, `moved` / `draftObject` win.
  let moved = $state.raw<Map<number, Place>>(new Map());
  let draftObject = $state.raw<StageObject | null>(null);
  $effect(() => { void show; untrack(() => { if (!dragging) { moved = new Map(); draftObject = null; } }); });
  const placed = $derived((show?.fixtures ?? []).flatMap((f): Place[] => {
    const m = moved.get(f.id) ?? arranging?.get(f.id);
    return m ? [m] : f.position ? [{ fixture: f.id, position: f.position, rotation: f.rotation ?? null }] : [];
  }));
  const arriving = $derived(placed.filter((p) => !byId.get(p.fixture)?.position).map((p) => p.fixture).join());
  let wasArranging = false;
  $effect(() => {
    void show;
    if (arr || wasArranging) post?.({ places: placed });
    wasArranging = !!arr;
  });
  const objects = $derived((show?.stage ?? []).map((o) => (draftObject?.id === o.id ? draftObject : o)));
  $effect(() => { post?.({ objects: $state.snapshot(objects) as StageObject[] }); });

  function edit(cmd: Record<string, unknown>) {
    engine.send({ cmd: 'edit', ...cmd } as unknown as Command).catch((e) => {
      ui.echo = { text: (e as Error).message, error: true };
      moved = new Map(); draftObject = null; sentFixtures = '';
      if (show) post?.({ fixtures: rigOf(show) });
    });
  }
  function putPlaces(places: { fixture: number; position: V3 | null; rotation: V3 | null }[]) {
    if (!places.length) return;
    patchDraft.placed(places);
    edit({ op: 'place_fixtures', places });
  }
  const putObject = (object: StageObject) => edit({ op: 'put_stage_object', object });

  // ---- The view: kept with the window
  const readCam = (s: unknown): Camera | null => {
    const n = String(s ?? '').split(',').map(Number);
    return n.length === 6 && n.every(Number.isFinite) ? { yaw: n[0], pitch: n[1], dist: n[2], target: [n[3], n[4], n[5]] } : null;
  };
  let cam = $state.raw<Camera>(untrack(() => readCam(settings.cam)) ?? frame([], 1.6));
  /** False until the user moved the view: it then keeps the whole rig in the picture. */
  let own = $state(untrack(() => !!readCam(settings.cam)));
  // A view that didn't come from here: saved settings were loaded into this window.
  let known = untrack(() => settings.cam);
  $effect(() => {
    if (settings.cam === known) return;
    known = settings.cam;
    clearTimeout(saving);
    const c = readCam(known);
    if (c) cam = c;
    own = !!c;
  });
  const corners = $derived([...placed.map((p) => toView(p.position)), ...objects.flatMap((o) => {
    const c = toView(o.position), r = turned(o.rotation), s: V3 = [o.size[0] / 2, o.size[2] / 2, o.size[1] / 2];
    return [-1, 1].flatMap((a) => [-1, 1].map((b): V3 => [c[0] + r[0][0] * s[0] * a + r[2][0] * s[2] * b, c[1] + s[1], c[2] + r[0][2] * s[0] * a + r[2][2] * s[2] * b]));
  })]);
  $effect(() => { if (!own && W > 0 && H > 0 && !dragging) cam = frame(corners, W / H); });
  $effect(() => { post?.({ cam }); });
  $effect(() => { lastView.id = id; lastView.cam = cam; });
  onDestroy(() => { if (lastView.id === id) lastView.cam = null; });
  let saving: ReturnType<typeof setTimeout> | undefined;
  function turn(c: Camera) {
    cam = c; own = true;
    clearTimeout(saving);
    saving = setTimeout(saveCam, 1000);
  }
  const camText = $derived([cam.yaw, cam.pitch, cam.dist, ...cam.target].map((v) => Math.round(v * 100) / 100).join());
  function saveCam() { saving = undefined; known = camText; screens.setWindowSettings(id, { cam: known }); }
  onDestroy(() => clearTimeout(saving));
  /** Back to the view a new window has: from the audience, everything in the picture, also when the rig changes. */
  function resetView() {
    clearTimeout(saving); saving = undefined;
    own = false; known = '';
    screens.setWindowSettings(id, { cam: '' });
  }
  const view = (yaw: number, pitch: number) => turn(frame(corners, W / H, yaw, pitch));
  let viewAt = $state<DOMRect | null>(null);
  const VIEWS: { words: string; name: string; note?: string }[] = [{ words: 'fit', name: 'Fit', note: 'the whole stage' }, { words: 'selected', name: 'Fit Selected' }, { words: 'front', name: 'Front' }, { words: 'side', name: 'Side' }, { words: 'top', name: 'Top' }];
  /** Stored views (MA3 Camera pool): in the show, for every 3D window on every screen. */
  const CAMERAS = 'camera';
  const cameras = $derived(screens.saved(CAMERAS));
  const atCamera = $derived(cameras.find((s) => s.settings.cam === camText));
  let storing = $state(false);
  function setView(v: string) {
    viewAt = null;
    if (v.startsWith('=')) { const c = readCam(findSaved(cameras, v.slice(1))?.settings.cam); if (c) turn(c); return; }
    // Fit keeps the direction you look in, as on MA3.
    if (v === 'fit') turn(frame(corners, W / H, cam.yaw, cam.pitch));
    else if (v === 'selected') { if (chosenPlaces.length) turn(frame(chosenPlaces.map((p) => toView(p.position)), W / H, cam.yaw, cam.pitch, false)); }
    else view(...({ front: [0, 8], side: [90, 8], top: [0, 89] } as Record<string, [number, number]>)[v]);
  }
  function label(id: number) {
    const name = byId.get(id)?.name ?? '';
    return settings.label === 'name' ? name || String(id) : settings.label === 'both' ? `${id} ${name}` : String(id);
  }
  const zoomed = (f: number, c = cam): Camera => ({ ...c, dist: Math.max(1.5, Math.min(60, c.dist * f)) });
  const pivoted = (dx: number, dy: number, c = cam): Camera => ({ ...c, yaw: c.yaw - dx * 0.3, pitch: Math.max(-80, Math.min(89, c.pitch + dy * 0.3)) });
  function slid(dx: number, dy: number, c = cam): Camera {
    const k = c.dist / Math.max(200, H * 1.2), a = (c.yaw * Math.PI) / 180, s = Math.sin((c.pitch * Math.PI) / 180), u = Math.cos((c.pitch * Math.PI) / 180);
    // Along the picture's own right and up.
    return { ...c, target: [c.target[0] - dx * k * Math.cos(a) - dy * k * s * Math.sin(a), c.target[1] + dy * k * u, c.target[2] + dx * k * Math.sin(a) - dy * k * s * Math.cos(a)] };
  }

  // ---- Fingers: one (or the left button) taps, slides the view, lassoes or (Setup) moves things; two, the right button or Shift turn the view; pinch and wheel zoom.
  let setup = $state(false);
  let lasso = $state(false);
  let object = $state<number | null>(null);
  const picked = $derived(setup ? objects.find((o) => o.id === object) ?? null : null);
  $effect(() => { post?.({ setup: { on: setup, object: picked?.id ?? null } }); });
  // Fixtures picked anywhere (sheet, groups pool, command line) take over from a picked floor or box.
  $effect(() => { if (selKey) untrack(() => { object = null; }); });
  let dragging = $state(false);
  let box = $state<{ x0: number; y0: number; x1: number; y1: number } | null>(null);
  let el: HTMLElement | undefined = $state();
  const at = (e: PointerEvent): [number, number] => { const r = el!.getBoundingClientRect(); return [((e.clientX - r.left) * W) / r.width, ((e.clientY - r.top) * H) / r.height]; };
  const spots = $derived(placed.flatMap((p) => { const s = project(cam, W, H, toView(p.position)); return s ? [{ p, x: s[0], y: s[1], z: s[2] }] : []; }));
  function fixtureAt(x: number, y: number, touch: boolean): Place | null {
    let best: Place | null = null, d = touch ? 34 : 24;
    for (const s of spots) { const e = Math.hypot(s.x - x, s.y - y); if (e < d) { d = e; best = s.p; } }
    return best;
  }
  function objectAt(x: number, y: number): StageObject | null {
    const r = rayAt(cam, W, H, x, y);
    let best: StageObject | null = null, d = Infinity;
    for (const o of objects) { const t = hitBox(r, toView(o.position), turned(o.rotation), [o.size[0], o.size[2], o.size[1]]); if (t !== null && t < d) { d = t; best = o; } }
    return best;
  }

  const fingers = new Map<number, [number, number]>();
  let drop: (() => void) | null = null;
  function down(e: PointerEvent) {
    const target = e.currentTarget as HTMLElement, p0 = at(e), touch = e.pointerType !== 'mouse';
    fingers.set(e.pointerId, p0);
    const second = fingers.size > 1;
    if (second) { drop?.(); drop = null; }
    const pivot = (e.shiftKey && e.button === 0) || e.button === 2, slide = e.button === 1;
    const hit = second || pivot || slide ? null : fixtureAt(...p0, touch);
    const mayMove = setup && rights.canProgram;
    const onObject = mayMove && !hit && picked && !lasso && objectAt(...p0)?.id === picked.id ? picked : null;
    let far = false, cancelled = second;
    // While arranging, dragging one of them moves the whole arrangement.
    const center = arr && hit && mayMove && selection.includes(hit.fixture) ? arr.center : null;
    const group = arr ? [] : hit && mayMove ? (selection.includes(hit.fixture) ? placed.filter((p) => selection.includes(p.fixture)) : [hit]) : [];
    const from = arr ? center && hit!.position : hit && mayMove ? hit.position : onObject?.position ?? null;
    const mover = from ? mover3d(from, p0) : null;
    if (!second && !pivot && !slide) drop = () => {
      cancelled = true; box = null; dragging = false;
      if (arr && center) arr.center = center;
      if (group.length && far) post?.({ places: group });
      moved = new Map(); draftObject = null;
    };
    startDrag(target, e, {
      move: (m) => {
        const was = fingers.get(m.pointerId), now = at(m);
        if (!was) return;
        if (!far && Math.hypot(now[0] - p0[0], now[1] - p0[1]) < (touch ? 14 : 5)) return;
        if (!far) {
          far = true;
          if (!second) fingers.set(m.pointerId, now);
          if (mover) turn(cam); // from here on the view stays put
        }
        const dx = now[0] - was[0], dy = now[1] - was[1];
        if (fingers.size > 1) {
          const other = [...fingers].find(([k]) => k !== m.pointerId)![1];
          const a = Math.hypot(was[0] - other[0], was[1] - other[1]), b = Math.hypot(now[0] - other[0], now[1] - other[1]);
          turn(pivoted(dx / 2, dy / 2, a > 0 && b > 0 ? zoomed(a / b) : cam));
        } else if (cancelled) { /* the other finger of a pinch went up first */ }
        else if (pivot) turn(pivoted(dx, dy));
        else if (slide) turn(slid(dx, dy));
        else if (mover) {
          dragging = true;
          const d = mover(now, m.altKey);
          if (d && arr && center) arr.center = add(center, d).map((v) => Math.round(v * 100) / 100) as V3;
          else if (d && group.length) {
            const ps = group.map((p): Place => ({ ...p, position: add(p.position, d).map((v) => Math.round(v * 100) / 100) as V3 }));
            moved = new Map(ps.map((p) => [p.fixture, p]));
            post?.({ places: ps });
          } else if (d && onObject) draftObject = { ...onObject, position: add(onObject.position, d).map((v) => Math.round(v * 100) / 100) as V3 };
        } else if (lasso) { dragging = true; box = { x0: p0[0], y0: p0[1], x1: now[0], y1: now[1] }; }
        else turn(slid(dx, dy));
        fingers.set(m.pointerId, now);
      },
      end: (_e, lost) => {
        fingers.delete(e.pointerId);
        if (cancelled || pivot || slide) return;
        if (lost) { drop?.(); drop = null; return; }
        drop = null; dragging = false;
        if (!far) return tap(hit, p0);
        if (box) { const b = box; box = null; return pickBox(b); }
        if (moved.size) putPlaces([...moved.values()]);
        else if (draftObject) putObject(draftObject);
      },
    });
  }
  /** How far a thing at `from` (show metres) goes when the pointer goes from `p0` to `p`: in the plane the view faces, in 0.1 m steps (Alt: free). */
  function mover3d(from: V3, p0: [number, number]) {
    const axis = facing(cam), v = toView(from), start = onPlane(rayAt(cam, W, H, ...p0), axis, v[axis]);
    return (p: [number, number], free: boolean): V3 | null => {
      const now = start && onPlane(rayAt(cam, W, H, ...p), axis, v[axis]);
      if (!now) return null;
      const d = toShow([now[0] - start[0], now[1] - start[1], now[2] - start[2]]);
      const still = toShow([axis === 0 ? 1 : 0, axis === 1 ? 1 : 0, axis === 2 ? 1 : 0]);
      return d.map((x, i) => (still[i] ? 0 : free ? x : snapped(from[i] + x) - from[i])) as V3;
    };
  }
  function tap(hit: Place | null, p: [number, number]) {
    if (hit) {
      object = null;
      // A tap with something typed completes the command, as on MA3.
      ui.object(`Fixture ${hit.fixture}`, () => engine.fire({ cmd: 'select', fixtures: [hit.fixture], mode: 'toggle' }));
    } else if (setup && !arr) object = objectAt(...p)?.id ?? null;
  }
  function pickBox(b: { x0: number; y0: number; x1: number; y1: number }) {
    const [lx, hx, ly, hy] = [Math.min(b.x0, b.x1), Math.max(b.x0, b.x1), Math.min(b.y0, b.y1), Math.max(b.y0, b.y1)];
    // Selection order = the way it was dragged, as in the Layout view.
    const dir = b.x1 < b.x0 ? -1 : 1;
    const ids = spots.filter((s) => s.x >= lx && s.x <= hx && s.y >= ly && s.y <= hy).sort((a, c) => dir * (a.x - c.x)).map((s) => s.p.fixture);
    if (!ids.length) return;
    object = null;
    const mode = ui.lassoMode;
    engine.fire({ cmd: 'select', fixtures: ids, mode });
    ui.lassoDone(ids, mode);
  }
  function wheel(node: HTMLElement) {
    const f = (e: WheelEvent) => { e.preventDefault(); turn(zoomed(Math.exp(e.deltaY * 0.0015))); };
    node.addEventListener('wheel', f, { passive: false });
    return () => node.removeEventListener('wheel', f);
  }

  // ---- Setup's fields
  const byId = $derived(new Map((show?.fixtures ?? []).map((f) => [f.id, f])));
  const chosen = $derived(selection.flatMap((n) => byId.get(n) ?? []));
  const homeless = $derived((chosen.length ? chosen : show?.fixtures ?? []).filter((f) => !f.position));
  const chosenPlaces = $derived(chosen.flatMap((f) => placed.find((p) => p.fixture === f.id) ?? []));
  const type = $derived(chosen.length && chosen.every((f) => f.fixture_type === chosen[0].fixture_type) ? show?.fixture_types.find((t) => t.id === chosen[0].fixture_type) : undefined);
  const zooms = $derived(!!type?.modes.some((m) => m.channels.some((c) => c.attribute === 'Zoom')));
  const lookOf = (t: NonNullable<typeof type>) => t.look ?? guessLook(t.modes[0]?.channels ?? []);
  const who = $derived(picked ? picked.name : chosen.length === 1 ? `${chosen[0].id} ${chosen[0].name}` : chosen.length ? `${chosen.length} fixtures` : 'Nothing selected');

  type Row = 'position' | 'rotation' | 'size';
  const ROWS: { row: Row; keys: string[]; unit: string }[] = [
    { row: 'position', keys: ['X', 'Y', 'Z'], unit: 'm' }, { row: 'rotation', keys: ['Rot X', 'Rot Y', 'Rot Z'], unit: '°' }, { row: 'size', keys: ['Width', 'Depth', 'Height'], unit: 'm' }];
  const rows = $derived(picked ? ROWS : chosen.length ? ROWS.slice(0, 2) : []);
  const num = (v: number) => String(Math.round(v * 100) / 100);
  function values(row: Row, i: number): number[] {
    if (picked) return [(row === 'position' ? picked.position : row === 'size' ? picked.size : picked.rotation ?? [0, 0, 0])[i]];
    return chosenPlaces.map((p) => (row === 'position' ? p.position : p.rotation ?? [0, 0, 0])[i]);
  }
  function text(row: Row, i: number) {
    const v = values(row, i);
    if (!v.length) return '–';
    return v.every((x) => num(x) === num(v[0])) ? num(v[0]) : `${num(v[0])}…${num(v[v.length - 1])}`;
  }
  /** Dragging a number sideways changes it live: in 0.1 m or 1° steps, Alt finer. Several fixtures keep their distances. */
  let slidNumber = false;
  /** The field being dragged and how far it has gone. */
  let sliding = $state<{ row: Row; i: number; by: number } | null>(null);
  function slideNumber(row: Row, i: number, e: PointerEvent) {
    slidNumber = false;
    const obj = picked, group = chosenPlaces, from = values(row, i)[0];
    if (e.button !== 0 || from === undefined) return;
    const touch = e.pointerType !== 'mouse', turns = row === 'rotation';
    const [lo, hi] = turns ? [-360, 360] : row === 'size' ? [0.1, 200] : [-100, 100];
    const all = values(row, i), least = lo - Math.min(...all), most = hi - Math.max(...all);
    let by = 0;
    startDrag(e.currentTarget as HTMLElement, e, {
      move: (m) => {
        const dx = m.clientX - e.clientX;
        if (!slidNumber) {
          if (Math.abs(dx) < (touch ? 10 : 4)) return;
          slidNumber = dragging = true;
          turn(cam); // the view stays put
        }
        const fine = m.altKey, v = from + dx * (turns ? (fine ? 0.05 : 0.5) : fine ? 0.002 : 0.02);
        const to = turns ? (fine ? snapped(v) : Math.round(v)) : fine ? v : snapped(v);
        by = Math.max(least, Math.min(most, to - from));
        sliding = { row, i, by };
        const moveIt = (at: V3 | null | undefined) => { const a = [...(at ?? [0, 0, 0])] as V3; a[i] = Math.round((a[i] + by) * 100) / 100; return a; };
        if (obj) { draftObject = { ...obj, [row]: moveIt(obj[row]) }; return; }
        const ps = group.map((p): Place => (turns ? { ...p, rotation: moveIt(p.rotation) } : { ...p, position: moveIt(p.position) }));
        moved = new Map(ps.map((p) => [p.fixture, p]));
        post?.({ places: ps });
      },
      end: (_e, lost) => {
        if (!slidNumber) return;
        dragging = false; sliding = null;
        if (lost || !by) { moved = new Map(); draftObject = null; if (!obj) post?.({ places: group }); }
        else if (obj) { if (draftObject) putObject(draftObject); }
        else putPlaces([...moved.values()]);
      },
    });
  }
  function type3(row: Row, i: number, title: string, unit: string, e: MouseEvent) {
    const obj = picked, fs = chosen;
    calc.open({
      title, context: who, unit, value: Number(num(values(row, i)[0] ?? 0)), thru: !obj && fs.length > 1, anchor: (e.currentTarget as HTMLElement).getBoundingClientRect(),
      min: row === 'size' ? 0.01 : row === 'rotation' ? -360 : -100, max: row === 'size' ? 200 : row === 'rotation' ? 360 : 100,
      apply: (a, b) => {
        if (obj) {
          const v = [...(row === 'position' ? obj.position : row === 'size' ? obj.size : obj.rotation ?? [0, 0, 0])] as V3;
          v[i] = a;
          return putObject({ ...obj, [row]: v });
        }
        const vs = b === undefined ? fs.map(() => a) : thru(a, b, fs.length);
        putPlaces(fs.map((f, k) => {
          const p: { fixture: number; position: V3; rotation: V3 } = { fixture: f.id, position: [...(f.position ?? [0, 0, 4])] as V3, rotation: [...(f.rotation ?? [0, 0, 0])] as V3 };
          p[row === 'position' ? 'position' : 'rotation'][i] = vs[k];
          return p;
        }));
      },
    });
  }
  function spread() {
    const to = evenly(chosenPlaces.map((p) => p.position));
    putPlaces(chosenPlaces.map((p, i) => ({ ...p, position: to[i] })));
  }
  // ---- MA3 Setup > Arrangement: a grid or a circle, shown live, one edit on Apply.
  let arr = $state<Arrangement | null>(null);
  const arranging = $derived.by(() => {
    if (!arr) return null;
    const to = arranged(arr, chosen.map((f) => f.rotation));
    return new Map(chosen.map((f, i): [number, Place] => [f.id, { fixture: f.id, ...to[i] }]));
  });
  $effect(() => { if (!chosen.length) untrack(() => { arr = null; }); });
  const PLANES: { plane: Plane; name: string; axes: [string, string]; icon: 'cubeTop' | 'cubeFront' | 'cubeSide' }[] = [
    { plane: 'floor', name: 'Flat', axes: ['X', 'Y'], icon: 'cubeTop' }, { plane: 'front', name: 'Front', axes: ['X', 'Z'], icon: 'cubeFront' }, { plane: 'side', name: 'Side', axes: ['Y', 'Z'], icon: 'cubeSide' }];
  const axes = $derived(PLANES.find((p) => p.plane === arr?.plane)?.axes ?? ['X', 'Y']);
  function arrange(kind: Arrangement['kind']) {
    if (arr) { arr.kind = kind; return; }
    const ps = chosenPlaces.map((p) => p.position), n = chosen.length;
    const center = [0, 1, 2].map((i) => (ps.length ? snapped(ps.reduce((a, p) => a + p[i], 0) / ps.length) : i === 2 ? 4 : 0)) as V3;
    object = null;
    arr = { kind, plane: 'floor', center, columns: Math.ceil(Math.sqrt(n)), gapX: 1, gapY: 1, down: false, flipX: false, flipY: false, radius: Math.max(1, Math.round(n / Math.PI) / 2), grow: 0, start: 0, range: 360, face: null };
  }
  function applyArrangement() {
    if (!arranging) return;
    moved = arranging; arr = null;
    putPlaces([...moved.values()]);
  }
  interface Field { name: string; unit: string; get: () => number; set: (v: number) => void; min: number; max: number; /** Per step of the drag; how many pixels a step takes. */ step: number; px: number }
  const fields = $derived.by((): Field[] => {
    const a = arr;
    if (!a) return [];
    const m = { unit: 'm', step: 0.1, px: 5 }, deg = { unit: '°', step: 5, px: 5 }, n = Math.max(1, chosen.length);
    if (a.kind === 'grid') return [
      { name: 'Columns', unit: '', get: () => Math.min(n, a.columns), set: (v) => (a.columns = v), min: 1, max: n, step: 1, px: 14 },
      { name: 'Rows', unit: '', get: () => Math.ceil(n / Math.min(n, a.columns)), set: (v) => (a.columns = Math.ceil(n / v)), min: 1, max: n, step: 1, px: 14 },
      { name: `Gap ${axes[0]}`, ...m, get: () => a.gapX, set: (v) => (a.gapX = v), min: 0, max: 50 },
      { name: `Gap ${axes[1]}`, ...m, get: () => a.gapY, set: (v) => (a.gapY = v), min: 0, max: 50 }];
    return [
      { name: 'Radius', ...m, get: () => a.radius, set: (v) => (a.radius = v), min: 0, max: 50 },
      { name: 'Radius delta', ...m, get: () => a.grow, set: (v) => (a.grow = v), min: -50, max: 50 },
      { name: 'Angle start', ...deg, get: () => a.start, set: (v) => (a.start = v), min: -360, max: 360 },
      { name: 'Angle range', ...deg, get: () => a.range, set: (v) => (a.range = v), min: -3600, max: 3600 }];
  });
  const centers = $derived.by((): Field[] => { const a = arr; return a ? ['X', 'Y', 'Z'].map((k, i) => ({ name: `Center ${k}`, unit: 'm', step: 0.1, px: 5, get: () => a.center[i], set: (v) => (a.center[i] = v), min: -100, max: 100 })) : []; });
  let sliding2 = $state<{ name: string; by: number } | null>(null);
  function slideField(f: Field, e: PointerEvent) {
    slidNumber = false;
    if (e.button !== 0) return;
    const from = f.get(), touch = e.pointerType !== 'mouse';
    startDrag(e.currentTarget as HTMLElement, e, {
      move: (m) => {
        const dx = m.clientX - e.clientX;
        if (!slidNumber) { if (Math.abs(dx) < (touch ? 10 : 4)) return; slidNumber = true; turn(cam); }
        const step = m.altKey && f.unit ? f.step / 10 : f.step, to = Math.round((from + Math.round(dx / f.px) * step) * 100) / 100;
        f.set(Math.max(f.min, Math.min(f.max, to)));
        sliding2 = { name: f.name, by: f.get() - from };
      },
      end: (_e, lost) => { sliding2 = null; if (lost && slidNumber) f.set(from); },
    });
  }
  function typeField(f: Field, e: MouseEvent) {
    calc.open({ title: f.name, context: who, unit: f.unit, value: f.get(), min: f.min, max: f.max, integer: !f.unit, anchor: (e.currentTarget as HTMLElement).getBoundingClientRect(), apply: (v) => f.set(f.unit ? v : Math.round(v)) });
  }

  function placeNew(fs: Fixture[]) {
    const to = newRow(fs.length, placed.map((p) => p.position));
    putPlaces(fs.map((f, i) => ({ fixture: f.id, position: to[i], rotation: f.rotation ?? null })));
    engine.fire({ cmd: 'select', fixtures: fs.map((f) => f.id), mode: 'replace' });
    object = null;
  }
  function beam(e: MouseEvent) {
    const t = type!, l = lookOf(t);
    calc.open({
      title: 'Beam angle', context: t.name, unit: '°', value: zooms && l.zoom ? l.zoom[0] : l.beam, min: 0.5, max: 170, thru: zooms, anchor: (e.currentTarget as HTMLElement).getBoundingClientRect(),
      text: zooms && l.zoom ? `${l.zoom[0]} Thru ${l.zoom[1]}` : undefined,
      apply: (a, b) => edit({ op: 'set_fixture_look', fixture_type: t.id, look: { ...l, beam: a, zoom: b === undefined ? null : [a, b] } }),
    });
  }
  function addObject(name: string, size: V3, z: number) {
    const n = Math.max(0, ...objects.map((o) => o.id)) + 1;
    putObject({ id: n, name: objects.some((o) => o.name === name) ? `${name} ${n}` : name, position: [0, 0, z], rotation: [0, 0, 0], size });
    object = n;
  }
  function removeObject() { edit({ op: 'delete_stage_objects', ids: [object] }); object = null; }
  const labelled = $derived(setup || settings.labels === 'all' ? spots : settings.labels === 'selected' ? spots.filter((s) => selection.includes(s.p.fixture)) : []);
  clearCloses(() => storing, () => (storing = false));
</script>

{#snippet slider(name: string, unit: string, value: string, by: number | null, slides: boolean, down: (e: PointerEvent) => void, tap: (e: MouseEvent) => void)}
  <button type="button" class="tile f slide" class:sel={by !== null} title="Drag sideways, or tap to type" onpointerdown={down} onclick={(e) => { if (slidNumber) slidNumber = false; else tap(e); }}><span class="n top"><span>{name} {unit}</span>{#if by !== null}<b>{by > 0 ? '+' : ''}{num(by)}</b>{:else if slides}<i aria-hidden="true"><Icon n="left" size={9} /><Icon n="right" size={9} /></i>{/if}</span><span class="l m">{value}</span></button>
{/snippet}
{#snippet field(f: Field, unit = f.unit)}{@render slider(f.name, unit, num(f.get()), sliding2?.name === f.name ? sliding2.by : null, true, (e) => slideField(f, e), (e) => typeField(f, e))}{/snippet}

{#if viewAt}<PickDropdown at={viewAt} onclose={() => (viewAt = null)} spec={() => ({ title: 'View', numbers: false, choices: VIEWS.filter((v) => v.words !== 'selected' || chosenPlaces.length).map((v) => ({ ...v, no: '', on: false })).concat(cameras.map((s) => ({ words: '=' + s.name, no: '', name: s.name, note: 'stored', on: s === atCamera }))),
  actions: rights.canProgram ? [{ label: 'Store…', run: () => (storing = true) }] : [], onpick: (w) => w && setView(w) })} />{/if}
<div class="s3" class:beside class:setup bind:clientWidth={winW} bind:clientHeight={winH}>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="pic" bind:this={el} bind:clientWidth={W} bind:clientHeight={H} onpointerdown={down} oncontextmenu={(e) => e.preventDefault()} {@attach wheel}>
    <canvas {@attach stage}></canvas>
    {#if labelled.length}
      {#each labelled as s (s.p.fixture)}<span class="fid m" class:on={selection.includes(s.p.fixture)} style="transform:translate({s.x}px,{s.y}px) translate(-50%,-50%)">{label(s.p.fixture)}</span>{/each}
    {/if}
    {#if storing}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="store" onpointerdown={(e) => e.stopPropagation()} onkeydown={(e) => { if (e.key === 'Escape') storing = false; }}>
        <div class="sh"><b>Store view</b><button type="button" class="tile c" aria-label="Close" onclick={() => (storing = false)}><Icon n="close" /></button></div>
        <SavedSettings verb="Store" list={cameras} current={{ cam: camText }} start={atCamera?.name} onclose={() => (storing = false)}
          onsave={(n, c) => screens.setSaved(CAMERAS, withSaved(cameras, n, c))} ondelete={(n) => screens.setSaved(CAMERAS, withoutSaved(cameras, n))} />
      </div>
    {/if}
    {#if box}<div class="lasso" style="left:{Math.min(box.x0, box.x1)}px;top:{Math.min(box.y0, box.y1)}px;width:{Math.abs(box.x1 - box.x0)}px;height:{Math.abs(box.y1 - box.y0)}px"></div>{/if}
    {#if error}<div class="msg err">3D can't draw here: {error}</div>
    {:else if show && !placed.length && !objects.length && !setup}<div class="msg">No fixture has a place on the stage yet.{#if rights.canProgram && roomy}<br />Setup places them.{/if}</div>{/if}
    {#if roomy || setup}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="float" onpointerdown={(e) => e.stopPropagation()}>
        <button type="button" class="tile c fk" class:sel={lasso} aria-pressed={lasso} title="On: dragging selects fixtures. Off: dragging moves the view" onclick={() => (lasso = !lasso)}><span class="iw"><Icon n="lasso" /> Lasso</span></button>
        <button type="button" class="tile c fk" aria-haspopup="listbox" onclick={(e) => (viewAt = viewAt ? null : e.currentTarget.getBoundingClientRect())}><span class="iw">View <Icon n="down" /></span></button>
        <button type="button" class="tile c fk" disabled={!own} title="Back to the whole stage, seen from the audience" onclick={resetView}>Reset</button>
        {#if previewing}<button type="button" class="tile c fk" class:sel={preview} aria-pressed={preview} title="MA3 Follow Preview. On: shows Blind or Preview. Off: shows the stage" onclick={() => screens.setWindowSettings(id, { preview: !preview })}>Preview</button>{/if}
        {#if rights.canProgram}<button type="button" class="tile c fk" class:sel={setup} aria-pressed={setup} title="MA3 Setup: place fixtures, add floors and boxes" onclick={() => { applyArrangement(); setup = !setup; object = null; }}>{setup ? 'Done' : 'Setup'}</button>{/if}
      </div>
    {/if}
  </div>
  {#if setup}
    <section class="ed" aria-label="3D Setup" use:scrollbar>
      <div class="hd"><b>{who}</b></div>
      {#if arr}{@const a = arr}
        <div class="two">{#each [['grid', 'Grid', 'grid'], ['circle', 'Circle', 'circle']] as const as [kind, name, icon] (kind)}<button type="button" class="tile c k" class:sel={a.kind === kind} aria-pressed={a.kind === kind} onclick={() => arrange(kind)}><span class="iw"><Icon n={icon} /> {name}</span></button>{/each}</div>
        <div class="three">{#each PLANES as p (p.plane)}<button type="button" class="tile c k" class:sel={a.plane === p.plane} aria-pressed={a.plane === p.plane} title="Which way it lies (MA3 Axis Group Type)" onclick={() => (a.plane = p.plane)}><span class="iw"><Icon n={p.icon} /> {p.name}</span><small>{p.axes.join(' ')}</small></button>{/each}</div>
        <div class="three">{#each centers as f (f.name)}{@render field(f, '')}{/each}</div>
        <div class="two">{#each fields as f (f.name)}{@render field(f)}{/each}</div>
        {#if a.kind === 'grid'}
          <div class="three"><button type="button" class="tile c k" title="Which way it fills (MA3 Direction)" onclick={() => (a.down = !a.down)}><span class="iw"><Icon n={a.down ? 'gridByCol' : 'gridByRow'} /> {a.down ? 'Columns' : 'Rows'}</span><small>first</small></button>
            <button type="button" class="tile c k" class:sel={a.flipX} aria-pressed={a.flipX} title="Start at the other end of each row (MA3 Column Order)" onclick={() => (a.flipX = !a.flipX)}><span class="iw"><Icon n="gridFlipX" /> Flip {axes[0]}</span></button>
            <button type="button" class="tile c k" class:sel={a.flipY} aria-pressed={a.flipY} title="Start with the last row (MA3 Row Order)" onclick={() => (a.flipY = !a.flipY)}><span class="iw"><Icon n="gridFlipY" /> Flip {axes[1]}</span></button></div>
        {:else}
          <button type="button" class="tile c k" class:sel={a.face !== null} title="Turns the fixtures to the center; again: a quarter further (MA3 Rotate to Circle Center)" onclick={() => (a.face = a.face === null ? 0 : a.face === 270 ? null : a.face + 90)}>Turn to center<small>{a.face === null ? 'off' : a.face ? `+${a.face}°` : 'on'}</small></button>
        {/if}
        <div class="two gap foot"><button type="button" class="tile c k" onclick={() => (arr = null)}>Cancel</button><button type="button" class="tile c k go" onclick={applyArrangement}><span class="iw"><Icon n="check" /> Apply</span></button></div>
        <p>The picture shows where they go, in selection order. Drag one of them to move them all.</p>
      {:else}
      {#each rows as r (r.row)}
        <div class="three">{#each r.keys as k, i (k)}{@const by = sliding?.row === r.row && sliding.i === i ? sliding.by : null}{@render slider(k, r.unit, text(r.row, i), by, values(r.row, i).length > 0, (e) => slideNumber(r.row, i, e), (e) => type3(r.row, i, k, r.unit, e))}{/each}</div>
      {/each}
      {#if picked}
        <label class="tile f nm"><span class="n">NAME</span><input value={picked.name} onchange={(e) => putObject({ ...picked, name: e.currentTarget.value.trim() || picked.name })} spellcheck="false" /></label>
        <button type="button" class="tile c k" onclick={removeObject}><span class="iw"><Icon n="trash" /> Delete {picked.name}</span></button>
      {:else}
        {#if type}{@const l = lookOf(type)}<button type="button" class="tile f" title="Beam angle of every {type.name}" onclick={beam}><span class="n">BEAM ° · {type.name}</span><span class="l m">{zooms && l.zoom ? `${num(l.zoom[0])} Thru ${num(l.zoom[1])}` : num(l.beam)}</span></button>{/if}
        {#if homeless.length}<button type="button" class="tile c k" onclick={() => placeNew(homeless)}>Place {homeless.length} {chosen.length ? 'selected' : 'new'}<small>in a row, 4 m up</small></button>{/if}
        {#if chosenPlaces.length > 2}<button type="button" class="tile c k" onclick={spread}>Spread evenly<small>first to last</small></button>{/if}
        {#if chosen.length > 1}<div class="two"><button type="button" class="tile c k" onclick={() => arrange('grid')}><span class="iw"><Icon n="grid" /> Grid</span></button><button type="button" class="tile c k" onclick={() => arrange('circle')}><span class="iw"><Icon n="circle" /> Circle</span></button></div>{/if}
        {#if chosenPlaces.length}<button type="button" class="tile c k" onclick={() => putPlaces(chosenPlaces.map((p) => ({ fixture: p.fixture, position: null, rotation: null })))}>Take off the stage</button>{/if}
      {/if}
      <div class="two gap"><button type="button" class="tile c k" onclick={() => addObject('Floor', [12, 8, 0.1], -0.05)}><span class="iw"><Icon n="plus" /> Floor</span></button>
        <button type="button" class="tile c k" onclick={() => addObject('Box', [2, 1, 1], 0.5)}><span class="iw"><Icon n="plus" /> Box</span></button></div>
      <div class="three"><button type="button" class="tile c k" onclick={() => view(0, 8)}><span class="iw"><Icon n="cubeFront" /> Front</span></button><button type="button" class="tile c k" onclick={() => view(90, 8)}><span class="iw"><Icon n="cubeSide" /> Side</span></button><button type="button" class="tile c k" onclick={() => view(0, 89)}><span class="iw"><Icon n="cubeTop" /> Top</span></button></div>
      <p>Drag a number sideways to change it, tap to type. Dragging in the picture moves in the plane you look at: Top for the floor plan, Front for sideways and up.</p>
      {/if}
    </section>
  {/if}
</div>

<style>
  .s3 { display: flex; flex-direction: column; width: 100%; height: 100%; min-height: 0; overflow: hidden; background: #000; }
  .s3.beside { flex-direction: row; }
  .pic { position: relative; flex: 1 1 0; min-width: 0; min-height: 0; overflow: hidden; touch-action: none; user-select: none; }
  canvas { display: block; position: absolute; inset: 0; width: 100%; height: 100%; }
  .float { position: absolute; top: 6px; right: 6px; left: 6px; display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 4px; pointer-events: none; }
  .float > * { pointer-events: auto; }
  .store { position: absolute; z-index: 3; top: 44px; right: 6px; width: min(340px, calc(100% - 12px)); max-height: calc(100% - 50px); overflow-y: auto; box-sizing: border-box; border: 1px solid #4a4a4a; box-shadow: 0 10px 30px #000c; background: var(--win); touch-action: auto; }
  .sh { display: flex; align-items: center; justify-content: space-between; height: 34px; padding-left: 12px; font-size: 12px; color: var(--bright); }
  .sh .tile { width: 40px; height: 34px; }
  .fk { height: 34px; width: auto; min-width: 60px; padding: 0 12px; opacity: .85; }
  .fk:disabled { opacity: .4; }
  .fid { max-width: 130px; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; position: absolute; left: 0; top: 0; padding: 0 3px; font-size: 10px; line-height: 14px; background: #000a; color: #cfcfcf; border: 1px solid #555; border-radius: 2px; pointer-events: none; }
  .fid.on { color: var(--sel); border-color: var(--sel-line); background: var(--sel-bg); z-index: 1; }
  .lasso { position: absolute; border: 1px solid var(--sel); background: #ffd60014; pointer-events: none; }
  .msg { position: absolute; inset: 0; display: grid; place-content: center; text-align: center; padding: 44px 12px 12px; color: var(--dim); font-size: 12px; pointer-events: none; }
  .err { color: var(--warn); }
  .ed { flex: none; display: flex; flex-direction: column; gap: 2px; padding: 3px; background: var(--win); overflow-y: auto; max-height: 50%; border-top: 1px solid var(--line); box-sizing: border-box; }
  .beside .ed { width: 236px; max-height: none; border-top: 0; border-left: 1px solid var(--line); }
  .hd { flex: none; height: 24px; line-height: 24px; padding: 0 4px; font-size: 12px; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; color: var(--bright); }
  .three, .two { flex: none; display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 2px; }
  .two { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .gap { margin-top: 6px; }
  .f { flex: none; height: 42px; display: flex; flex-direction: column; justify-content: space-between; min-width: 0; }
  .slide { cursor: ew-resize; touch-action: pan-y; user-select: none; }
  .top { display: flex; justify-content: space-between; align-items: center; width: 100%; }
  .top i { display: flex; gap: 1px; color: var(--bright); opacity: .6; }
  .slide:hover .top i { opacity: 1; }
  .top b, .slide.sel .l { color: var(--sel); }
  .f .n { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .f .l { font-size: 12px; color: var(--bright); }
  .nm input { width: 100%; min-width: 0; background: none; border: 0; color: var(--bright); font: inherit; font-size: 13px; padding: 0; outline: none; }
  .k { flex: none; height: 40px; font-size: 12px; }
  .k small { display: block; font-size: 10px; color: var(--dim); }
  /* Always in reach, also when the fields scroll. */
  .foot { position: sticky; bottom: -3px; padding: 2px 0 3px; background: var(--win); }
  .go { color: var(--sel); border-color: var(--sel-line); }
  p { margin: 4px; font-size: 11px; line-height: 1.35; color: var(--dim); }
</style>
