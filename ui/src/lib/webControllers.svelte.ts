// Controllers this browser reads and forwards to the engine: MIDI ports
// (Web MIDI) and USB HID controllers such as the Traktor Kontrol F1
// (WebHID). So pultd can run on a server while the controllers are plugged
// into the touchscreen. Only screens with controller input on
// (lib/controller) read them; pultd takes each device from one screen and
// sends its keys and turns to one screen, so nothing doubles up.
//
// The engine treats them like its own ports: same device names, bindings,
// learn, feedback. MIDI feedback comes back as {type: "midi_out"}; a HID
// device's MIDI translation stays in the engine (pultd hid.rs), which sends
// the whole LED report as {type: "hid_out"}. While a screen forwards a
// device, the engine ignores its own copy of it.
//
// Browsers allow Web MIDI and WebHID only on HTTPS or localhost, and
// Safari has neither.

import { engine } from './engine.svelte';
import { controller } from './controller.svelte';

/** USB HID controllers the engine can bridge (pultd hid.rs KNOWN). */
export const HID_KNOWN = [{ vendorId: 0x17cc, productId: 0x1120, name: 'Traktor Kontrol F1' }];

// WebHID is not in TypeScript's DOM types yet: what is used here.
interface HIDInputReportEvent extends Event { device: HIDDev; reportId: number; data: DataView }
interface HIDDev extends EventTarget {
  opened: boolean; vendorId: number; productId: number; productName: string;
  open(): Promise<void>; close(): Promise<void>;
  sendReport(reportId: number, data: Uint8Array): Promise<void>;
}
interface HIDApi extends EventTarget {
  getDevices(): Promise<HIDDev[]>;
  requestDevice(o: { filters: { vendorId: number; productId: number }[] }): Promise<HIDDev[]>;
}
const hidApi = (): HIDApi | undefined => (globalThis.navigator as unknown as { hid?: HIDApi })?.hid;

/** Why this browser reads no controllers, or 'on'. */
export type WebState = 'on' | 'off' | 'insecure' | 'unsupported' | 'denied';

/** Ports the engine or the OS make that are not controllers (as pultd's is_own). */
const isOwn = (name: string) => name.startsWith('Pult') || name.includes('Midi Through');

class WebControllers {
  midi = $state<WebState>('off');
  hid = $state<WebState>('off');
  /** Devices this browser forwards now, as the engine names them. */
  names = $state<string[]>([]);
  error = $state('');

  private access: MIDIAccess | null = null;
  private hidDevs: HIDDev[] = [];
  private hidName = new Map<HIDDev, string>();
  private on = false;

  get secure(): boolean { return typeof window !== 'undefined' && window.isSecureContext; }
  get hidSupported(): boolean { return !!hidApi(); }

  start() {
    if (typeof window === 'undefined') return;
    engine.onControllerOut = (m) => this.out(m);
    engine.onDevicesAgain = () => { if (this.on) this.announce(); };
    const hid = hidApi();
    hid?.addEventListener('connect', () => void this.refreshHid());
    hid?.addEventListener('disconnect', () => void this.refreshHid());
    $effect.root(() => {
      $effect(() => {
        const want = controller.wantsInput;
        const connected = engine.connected;
        if (want && !this.on) void this.enable();
        else if (!want && this.on) this.disable();
        // Every (re)connect: tell the engine again what this screen reads.
        else if (want && connected) this.announce();
      });
    });
  }

  private async enable() {
    this.on = true;
    if (!this.secure) { this.midi = this.hid = 'insecure'; return; }
    if (!('requestMIDIAccess' in navigator)) this.midi = 'unsupported';
    else {
      try {
        // Sysex for LED colours (APC mini mk2) and displays; without if refused.
        this.access = await navigator.requestMIDIAccess({ sysex: true })
          .catch(() => navigator.requestMIDIAccess());
        this.access.onstatechange = () => this.attachMidi();
        this.midi = 'on';
      } catch {
        this.midi = 'denied';
      }
    }
    this.hid = this.hidSupported ? 'on' : 'unsupported';
    if (!this.on) return this.disable();
    this.attachMidi();
    await this.refreshHid();
  }

  private disable() {
    this.on = false;
    if (this.access) {
      for (const i of this.access.inputs.values()) i.onmidimessage = null;
      this.access.onstatechange = null;
      this.access = null;
    }
    for (const d of this.hidDevs) d.removeEventListener('inputreport', this.onReport as EventListener);
    this.hidDevs = [];
    this.hidName.clear();
    this.midi = this.hid = 'off';
    this.announce();
  }

  /** Listens to every MIDI input; called again when ports come and go. */
  private attachMidi() {
    if (!this.access) return;
    for (const input of this.access.inputs.values()) {
      if (isOwn(input.name ?? '') || input.state !== 'connected') continue;
      const device = input.name ?? input.id;
      input.onmidimessage = (ev) => {
        if (!ev.data) return;
        engine.post({ cmd: 'midi_in', device, data: Array.from(ev.data) });
      };
    }
    this.announce();
  }

  /** Opens HID devices this browser may use (picked once, see addHid). */
  private async refreshHid() {
    const hid = hidApi();
    if (!hid || !this.on || !this.secure) return;
    const devs = (await hid.getDevices()).filter((d) => HID_KNOWN.some((k) => k.vendorId === d.vendorId && k.productId === d.productId));
    for (const d of devs) {
      if (this.hidDevs.includes(d)) continue;
      try {
        if (!d.opened) await d.open();
        d.addEventListener('inputreport', this.onReport as EventListener);
        this.hidDevs.push(d);
      } catch (e) {
        this.error = `${d.productName}: ${(e as Error).message}`;
      }
    }
    this.hidDevs = this.hidDevs.filter((d) => devs.includes(d));
    this.announce();
  }

  /** Asks the browser for a USB controller (needs a tap: Chrome's picker). */
  async addHid() {
    const hid = hidApi();
    if (!hid) return;
    try {
      await hid.requestDevice({ filters: HID_KNOWN.map(({ vendorId, productId }) => ({ vendorId, productId })) });
      this.error = '';
    } catch (e) {
      this.error = (e as Error).message;
    }
    await this.refreshHid();
  }

  private onReport = (ev: HIDInputReportEvent) => {
    const device = this.hidName.get(ev.device);
    if (!device) return;
    const d = new Uint8Array(ev.data.buffer, ev.data.byteOffset, ev.data.byteLength);
    engine.post({ cmd: 'hid_in', device, report: [ev.reportId, ...d] });
  };

  private announcing = 0;
  private announce() {
    if (!engine.connected) return;
    const midi = this.on && this.access
      ? [...this.access.inputs.values()].filter((i) => i.state === 'connected' && !isOwn(i.name ?? '')).map((i) => i.name ?? i.id)
      : [];
    const hid = this.on ? this.hidDevs : [];
    const n = ++this.announcing;
    engine.send({ cmd: 'remote_devices', midi, hid: hid.map((d) => [d.vendorId, d.productId]) })
      .then((r: { hid: (string | null)[] }) => {
        if (n !== this.announcing) return;
        this.hidName.clear();
        hid.forEach((d, i) => { const name = r?.hid?.[i]; if (name) this.hidName.set(d, name); });
        this.names = [...midi, ...this.hidName.values()];
      })
      .catch((e) => console.warn('remote_devices', e.message));
  }

  /** Feedback from the engine for a device this browser reads. */
  private out(m: { type: string; device: string; data?: number[]; report?: number[] }) {
    if (m.type === 'midi_out' && m.data && this.access) {
      for (const o of this.access.outputs.values()) {
        if ((o.name ?? o.id) !== m.device) continue;
        try { o.send(m.data); } catch { /* sysex not allowed, or the port went */ }
      }
    } else if (m.type === 'hid_out' && m.report?.length) {
      for (const [d, name] of this.hidName) {
        if (name !== m.device) continue;
        d.sendReport(m.report[0], new Uint8Array(m.report.slice(1))).catch(() => { /* unplugged */ });
      }
    }
  }
}

export const webControllers = new WebControllers();
