import { app, Menu } from 'electron';
import { NAME } from './name';

/**
 * Only macOS shows a menu. Elsewhere it is invisible and there for its keys:
 * larger and smaller text, full screen.
 */
export function setMenu(quit: () => void) {
  const mac = process.platform === 'darwin';
  const view: Electron.MenuItemConstructorOptions[] = [
    { role: 'reload' },
    { type: 'separator' },
    { role: 'resetZoom' },
    { role: 'zoomIn' },
    // The same key without Shift.
    { role: 'zoomIn', accelerator: 'CommandOrControl+=', visible: false },
    { role: 'zoomOut' },
    { type: 'separator' },
    { role: 'togglefullscreen' },
  ];
  if (!app.isPackaged) view.push({ role: 'toggleDevTools' });
  Menu.setApplicationMenu(
    Menu.buildFromTemplate([
      ...(mac
        ? [
            {
              label: NAME,
              submenu: [
                { role: 'about' },
                { type: 'separator' },
                { role: 'hide' },
                { role: 'hideOthers' },
                { type: 'separator' },
                { label: `Quit ${NAME}`, accelerator: 'Command+Q', click: quit },
              ] as Electron.MenuItemConstructorOptions[],
            },
          ]
        : []),
      { role: 'editMenu' },
      { label: 'View', submenu: view },
      { role: 'windowMenu' },
    ]),
  );
}
