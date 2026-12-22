import type { addOns as english } from './add-ons-en.ts';

export const addOns: typeof english = {
  addOnsForMeow: 'Add-ons für Meow',
  addOnsForMeowHint:
    'Für Meow selbst gemacht, keine Erweiterungen für Chrome. Installiere nur Dateien von jemandem, dem du vertraust.',
  noAddOns: 'Keine Add-ons installiert.',
  installFromFile: 'Aus Datei installieren',
  checkingAddOn: 'Datei wird geprüft …',
  installingAddOn: 'Wird installiert …',
  addOnInstalled: (name, version) => `${name} ${version} ist installiert.`,
  addOnProblems: {
    unreadable: 'Die Datei lässt sich nicht lesen.',
    tooLarge: 'Die Datei ist größer als 32 MB. So große Add-ons installiert Meow nicht.',
    codeTooLarge:
      'Das Programm in diesem Add-on ist zu groß oder zu aufwendig. Solche Add-ons installiert Meow nicht.',
    invalid: 'Das ist kein Add-on für Meow, oder die Datei ist beschädigt.',
    needsNewerMeow: 'Dieses Add-on braucht eine neuere Version von Meow.',
    idTaken:
      'Dieses Add-on verwendet eine Kennung, die zu Meow selbst gehört. Deshalb lässt es sich nicht installieren.',
    unavailable: 'Auf diesem Computer können keine Add-ons laufen.',
    notStored:
      'Das Add-on konnte nicht gespeichert werden. Prüfe, ob genug Speicherplatz frei ist. Eine ältere Version funktioniert weiter.',
  },
  addOnVersion: (version) => `Version ${version}`,
  addOnAuthor: (name) => `Laut Datei von ${name}`,
  addOnMay: 'Es kann:',
  addOnMayAlso: 'Neu in dieser Version, es kann außerdem:',
  addOnMayAlready: 'Wie bisher kann es:',
  addOnMayNothing: 'Es braucht keinen Zugriff auf Websites oder deine Daten.',
  addOnWebsites: (sites) => `Websites: ${sites}`,
  allWebsites: 'alle',
  addOnPermissions: {
    changePages: 'Webseiten lesen und ändern',
    changeRequests: 'blockieren, umleiten und ändern, was Webseiten laden',
    controlTabs:
      'deine Tabs und Fenster sehen und steuern und über Adressen, die es öffnet, Daten nach außen senden',
    readClipboard: 'die Zwischenablage lesen',
    manageDownloads:
      'Downloads starten, sehen und öffnen und über Adressen, die es lädt, Daten nach außen senden',
    useInternet: 'Daten mit dem Internet austauschen',
    noticeCleanup: 'sehen, wann du Browserdaten löschst',
    writeClipboard: 'die Zwischenablage ändern',
    changeAppearance: 'das Aussehen von Meow ändern',
    showNotifications: 'Benachrichtigungen zeigen',
  },
  installAddOnQuestion: (name) => `${name} installieren?`,
  updateAddOnQuestion: (name) => `${name} aktualisieren?`,
  replaceAddOnQuestion: (name) => `${name} ersetzen?`,
  replacedAddOn: {
    newer: (version) => `Ersetzt Version ${version}. Daten und Einstellungen bleiben.`,
    same: () => 'Diese Version ist schon installiert. Daten und Einstellungen bleiben.',
    older: (version) =>
      `Diese Version ist älter als die installierte Version ${version}. Vielleicht versteht sie die Daten der neueren nicht.`,
    unknown: (version) =>
      `Ersetzt Version ${version}. Meow kann nicht erkennen, welche neuer ist. Daten und Einstellungen bleiben.`,
  },
  acceptAddOn: {
    install: 'Installieren',
    update: 'Aktualisieren',
    replace: 'Ersetzen',
    installOlder: 'Ältere Version installieren',
    allowAndUpdate: 'Erlauben und aktualisieren',
    allowAndReplace: 'Erlauben und ersetzen',
  },
  addOnFailed: 'Wegen eines Fehlers beendet.',
  addOnUnusable:
    'Kann nicht laufen. Installiere eine aktuelle Datei dieses Add-ons, oder entferne es.',
  startAgain: 'Neu starten',
  startAddOnAgain: (name) => `${name} neu starten`,
  addOnSettings: (name) => `Einstellungen von ${name}`,
  removeAddOnQuestion: (name) => `${name} entfernen?`,
  removeAddOnLoss: 'Auch die Einstellungen und alles, was es gespeichert hat, werden gelöscht.',
};
