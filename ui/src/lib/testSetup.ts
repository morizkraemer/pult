// Node 25 has a localStorage of its own that is there but doesn't work without
// a file to keep it in. The tests want none, as in older versions.
if (typeof (globalThis as { localStorage?: Storage }).localStorage?.getItem !== 'function') {
  Object.defineProperty(globalThis, 'localStorage', { value: undefined, configurable: true, writable: true });
}
