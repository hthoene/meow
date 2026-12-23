import type { system as english } from './system-en.ts';

export const system: typeof english = {
  system: 'System',
  defaultBrowser: 'Standardbrowser',
  makeDefault: 'Meow als Standard festlegen',
  linksOpenIn: {
    meow: 'Links aus Mail, Chat und anderen Programmen öffnen sich in Meow.',
    another: 'Links aus Mail, Chat und anderen Programmen öffnen sich in einem anderen Browser.',
    notInstalled:
      'Links aus Mail, Chat und anderen Programmen können sich in diesem Meow nicht öffnen, weil es nicht mit dem Installer eingerichtet wurde.',
    failed:
      'Das hat nicht geklappt. Wähle Meow in den Einstellungen deines Systems als Browser aus.',
  },
  confirmDefault: {
    windows: 'Windows bittet dich, die Änderung zu bestätigen.',
    linux: '',
    macOs: 'macOS bittet dich, die Änderung zu bestätigen.',
  },
};
