import type { imports as english } from './import-en.ts';

export const imports: typeof english = {
  savePasswords: 'Speichern von Passwörtern anbieten',
  savePasswordsHint:
    'Meow fragt nach der Anmeldung auf einer Website. Schalte das aus, wenn das schon ein Passwortmanager macht.',
  importData: 'Aus einem anderen Browser übernehmen',
  importDataHint:
    'Kopiert Lesezeichen, Verlauf und Passwörter. Der andere Browser bleibt, wie er ist.',
  importOpen: 'Übernehmen…',
  importFrom: 'Browser',
  importSource: (browser, profile) => `${browser} – ${profile}`,
  noOtherBrowser:
    'Meow hat auf diesem Computer keinen anderen Browser gefunden. Eine Datei mit Passwörtern kannst du trotzdem übernehmen.',
  passwords: 'Passwörter',
  importBookmarksHint: 'Nur die, die Meow noch nicht hat.',
  importHistoryHint: 'Seiten aus den letzten 90 Tagen.',
  importPasswordsHint: 'Browser geben sie nur als Datei heraus.',
  exportSteps: {
    chromium: (address, browser) => [
      `Öffne ${address} in ${browser}.`,
      'Wähle „Passwörter exportieren“ oder „Datei herunterladen“ und speichere die Datei.',
      'Wähle diese Datei hier aus.',
    ],
    edge: (address) => [
      `Öffne ${address} in Edge.`,
      'Öffne das Menü „…“ neben „Kennwörter“, wähle „Kennwörter exportieren“ und speichere die Datei.',
      'Wähle diese Datei hier aus.',
    ],
    firefox: (address) => [
      `Öffne ${address} in Firefox.`,
      'Öffne dort das Menü „…“, wähle „Passwörter exportieren…“ und speichere die Datei.',
      'Wähle diese Datei hier aus.',
    ],
    unknown: () => [
      'Exportiere die Passwörter im anderen Browser als CSV-Datei.',
      'Wähle diese Datei hier aus.',
    ],
  },
  chooseFile: 'Datei wählen…',
  noFileChosen: 'Keine Datei gewählt',
  importStart: 'Übernehmen',
  importing: 'Wird übernommen…',
  importFinished: 'Übernahme fertig',
  imported: (added, kept, leftOut) => {
    const parts = [added === 0 ? 'Nichts Neues' : `${number(added)} übernommen`];
    if (kept > 0) parts.push(`${number(kept)} schon vorhanden`);
    if (leftOut > 0) parts.push(`${number(leftOut)} in Meow nicht nutzbar`);
    return parts.join(', ');
  },
  passwordsImported: (added, kept, leftOut) => {
    const parts = [added === 0 ? 'Nichts Neues' : `${number(added)} in Meow gespeichert`];
    if (kept > 0) parts.push(`${number(kept)} behalten, weil Meow ein anderes Passwort hat`);
    if (leftOut > 0) parts.push(`${number(leftOut)} in Meow nicht nutzbar`);
    return parts.join(', ');
  },
  importProblems: {
    unreadable:
      'Meow konnte nichts lesen. Schließe den anderen Browser und versuche es noch einmal.',
    damaged: 'Die Datei des anderen Browsers ist beschädigt.',
    tooLarge: 'Die Datei des anderen Browsers ist zu groß.',
    notStored:
      'Meow konnte nichts speichern. Prüfe, ob die Festplatte voll ist, und versuche es noch einmal.',
  },
  passwordFileProblems: {
    unreadable: 'Meow konnte die Datei nicht lesen. Wähle sie noch einmal aus.',
    damaged:
      'Das ist keine Datei mit Passwörtern. Exportiere sie noch einmal und wähle die CSV-Datei aus.',
    tooLarge: 'Die Datei ist zu groß. Möglich sind 3.000 Passwörter und 1.000 KB.',
    notStored: 'Meow konnte nichts speichern. Versuche es noch einmal.',
  },
  deleteFile: 'Lösche jetzt die Datei mit deinen Passwörtern',
  deleteFileHint: (name) =>
    `Wer „${name}“ öffnen kann, kann alle Passwörter darin lesen. Leere auch den Papierkorb.`,
};

function number(count: number): string {
  return count.toLocaleString('de');
}
