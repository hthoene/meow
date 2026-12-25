import type { modules as english } from './modules-en.ts';

export const modules: typeof english = {
  buttonInToolbar: 'Knopf in der Symbolleiste',
  resetSettings: 'Einstellungen zurücksetzen',
  undoReset: 'Zurücksetzen rückgängig machen',
  oneEntryPerLine: 'Eine Angabe pro Zeile',
  chooseColor: (setting) => `Farbe für ${setting} wählen`,
  decrease: (setting) => `${setting} verringern`,
  increase: (setting) => `${setting} erhöhen`,
  timeUnits: {
    m: (count) => (count === 1 ? 'Minute' : 'Minuten'),
    h: (count) => (count === 1 ? 'Stunde' : 'Stunden'),
    d: (count) => (count === 1 ? 'Tag' : 'Tage'),
  },
  unitOf: (setting) => `Einheit für ${setting}`,
};
