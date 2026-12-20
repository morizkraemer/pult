// Only the Server address window uses this.
const { contextBridge, ipcRenderer } = require('electron');
contextBridge.exposeInMainWorld('pultDesktop', { setServer: (url) => ipcRenderer.send('pult:server', String(url)) });
