import type { mainMenu as english } from './main-menu-en.ts';

export const mainMenu: typeof english = {
  menu: 'Menü',
  newWindow: 'Neues Fenster',
  newPrivateWindow: 'Neues privates Fenster',
  zoom: 'Zoom',
  zoomIn: 'Vergrößern',
  zoomOut: 'Verkleinern',
  zoomSign: (percent) => `Zoom: ${percent}`,
  resetZoom: 'Zurücksetzen',
  fullScreen: 'Vollbild',
  findOnPage: 'Auf der Seite suchen',
  print: 'Drucken',
  keys: { control: 'Strg', shift: 'Umschalt', delete: 'Entf' },
};
