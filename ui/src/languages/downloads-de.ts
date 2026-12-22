import type { downloads as english } from './downloads-en.ts';

export const downloads: typeof english = {
  downloads: 'Downloads',
  downloadButton: (loading, isWaiting) => {
    if (isWaiting) return 'Downloads: Eine Datei wartet auf deine Entscheidung';
    return loading > 0 ? `Downloads: ${String(loading)} in Arbeit` : 'Downloads';
  },
  noDownloads: 'Noch keine Downloads',
  clearDownloads: 'Liste leeren',
  ofTotal: (received, total) => `${received} von ${total}`,
  timeLeft: (time) => `noch ${time}`,
  downloadStates: {
    paused: 'Angehalten',
    missing: 'Verschoben oder gelöscht',
    cancelled: 'Abgebrochen',
  },
  downloadDangers: {
    fileType:
      'Dateien dieser Art können deinem Computer schaden. Behalte sie nur, wenn du der Quelle vertraust.',
    harmful:
      'Diese Datei ist wahrscheinlich gefährlich. Lösche sie, wenn du nicht genau weißt, was sie ist.',
    insecure: 'Sie kam über eine unsichere Verbindung. Andere könnten sie verändert haben.',
  },
  downloadFailures: {
    network: 'Fehlgeschlagen: Verbindung unterbrochen',
    website: 'Fehlgeschlagen: Die Website stellt die Datei nicht bereit',
    diskFull: 'Fehlgeschlagen: Nicht genug Speicherplatz',
    disk: 'Fehlgeschlagen: Die Datei lässt sich in diesem Ordner nicht speichern',
    blocked: 'Fehlgeschlagen: Zu deiner Sicherheit blockiert',
    unknown: 'Fehlgeschlagen',
  },
  downloadActions: {
    pause: 'Anhalten',
    resume: 'Fortsetzen',
    cancel: 'Abbrechen',
    retry: 'Erneut versuchen',
    reveal: 'Im Ordner anzeigen',
    remove: 'Aus der Liste entfernen',
    keep: 'Behalten',
    discard: 'Löschen',
  },
  keepDownloading: 'Weiter herunterladen',
  downloadQuestions: {
    cancelDownloadsAndClose: {
      title: 'Schließen und Downloads abbrechen?',
      loss: describeLoss,
      confirm: 'Trotzdem schließen',
    },
    cancelDownloadsAndRestart: {
      title: 'Neu starten und Downloads abbrechen?',
      loss: describeLoss,
      confirm: 'Trotzdem neu starten',
    },
  },
  downloadFolder: 'Ordner',
  systemFolder: 'Standard verwenden',
  change: 'Ändern',
  askDownloadPlace: 'Bei jeder Datei nach dem Speicherort fragen',
  askDownloadPlaceHint: 'Sonst landen Dateien direkt im Ordner.',
  downloadButtonShown: 'Knopf in der Symbolleiste',
  downloadButtonShownHint:
    '„Automatisch“ zeigt ihn, sobald es einen Download gibt. Die Liste öffnet sich auch mit Strg + J, auf dem Mac mit Cmd + J. Nach einem Neustart ist sie wieder leer.',
};

function describeLoss(unfinished: number): string {
  return unfinished === 1
    ? '1 Download ist noch nicht fertig und geht verloren.'
    : `${String(unfinished)} Downloads sind noch nicht fertig und gehen verloren.`;
}
