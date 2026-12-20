// Only the Connect window gets this.
const { contextBridge, ipcRenderer } = require('electron');
contextBridge.exposeInMainWorld('pultDesktop', {
  connect: (url) => ipcRenderer.send('pult:connect', String(url)),
  onFound: (cb) => ipcRenderer.on('pult:found', (_e, list) => cb(list)),
});
