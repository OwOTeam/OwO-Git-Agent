import { contextBridge, ipcRenderer } from 'electron';
import type { Asked, BarColours, Closing, TrayWords } from './bridge';

// A sandboxed preload cannot load other files, so the names are written out.
// `tests/bridge.test.ts` compares them with `bridge.ts`.
contextBridge.exposeInMainWorld('owoDesktop', {
  platform: process.platform,
  setColours: (colours: BarColours) => ipcRenderer.send('owo:colours', colours),
  /** The page keeps the destinations. Only labels and opaque ids cross the bridge. */
  setTray: (words: TrayWords) => ipcRenderer.send('owo:tray', words),
  /** What closing the window means from now on. `null` asks the next time. */
  setClosing: (closing: Closing | null) => ipcRenderer.send('owo:closing', closing),
  /** The answer to `closing` and `quit`. */
  close: (closing: Closing) => ipcRenderer.send('owo:close', closing),
  /** At once after `quit`. Without it the window closes by itself. */
  heard: () => ipcRenderer.send('owo:heard'),
  show: () => ipcRenderer.send('owo:show'),
  /** The user picks a folder in the window of the system. `null` if they do not. */
  chooseFolder: (typed: string): Promise<string | null> => ipcRenderer.invoke('owo:folder', typed),
  onAsked: (listen: (asked: Asked) => void) => {
    const pass = (_: unknown, asked: Asked) => listen(asked);
    ipcRenderer.on('owo:asked', pass);
    return () => ipcRenderer.off('owo:asked', pass);
  },
});
