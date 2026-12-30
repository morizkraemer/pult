// What a Pult page may ask of the app (ui/src/lib/pageScale.ts).
const { contextBridge, ipcRenderer } = require('electron');
contextBridge.exposeInMainWorld('pultApp', {
  scale: (percent) => ipcRenderer.send('pult:scale', Number(percent)),
});
