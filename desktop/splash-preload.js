// Only the splash card gets this.
const { contextBridge, ipcRenderer } = require('electron');
contextBridge.exposeInMainWorld('pultDesktop', {
  connect: (url) => ipcRenderer.send('pult:connect', String(url)),
  close: () => ipcRenderer.send('pult:splash-close'),
  touch: (what) => ipcRenderer.send('pult:touch', String(what)),
  onState: (cb) => ipcRenderer.on('pult:splash', (_e, s) => cb(s)),
});
