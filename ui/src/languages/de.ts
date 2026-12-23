import { addOns } from './add-ons-de.ts';
import { bookmarks } from './bookmarks-de.ts';
import { downloads } from './downloads-de.ts';
import { errorPages } from './error-pages-de.ts';
import { history } from './history-de.ts';
import { mainMenu } from './main-menu-de.ts';
import { passwords } from './passwords-de.ts';
import { questions } from './questions-de.ts';
import { search } from './search-de.ts';
import { system } from './system-de.ts';
import { tabSigns } from './tab-signs-de.ts';
import { websites } from './websites-de.ts';
import type { Texts } from './en.ts';

export const de: Texts = {
  languageName: 'Deutsch',

  tabs: 'Tabs',
  newTab: 'Neuer Tab',
  closeTab: (title) => `${title} schließen`,
  tabGroup: (name: string, count: number) => `${name}, ${String(count)} Tabs`,
  tabsTidied: (count: number) =>
    count === 1 ? '1 unbenutzter Tab geschlossen' : `${String(count)} unbenutzte Tabs geschlossen`,
  undo: 'Rückgängig',
  tabMoved: (title: string, position: number, count: number) =>
    `${title} ist jetzt Tab ${String(position)} von ${String(count)}`,
  close: 'Schließen',
  pinTab: 'Anheften',
  unpinTab: 'Lösen',
  duplicateTab: 'Duplizieren',
  closeOtherTabs: 'Andere Tabs schließen',
  closeTabsAfter: 'Tabs nach diesem schließen',
  reopenTab: 'Geschlossenen Tab öffnen',
  recentlyClosed: 'Kürzlich geschlossen',
  sideWidth: 'Breite der Tabliste',
  sideWidthHelp:
    'Zieh oder nutze die Pfeiltasten, um die Breite zu ändern. Doppelklick oder Enter setzt sie zurück.',
  pixels: (count) => `${String(count)} Pixel`,

  window: 'Fenster',
  minimize: 'Minimieren',
  maximize: 'Maximieren',
  restore: 'Verkleinern',
  closeWindow: 'Fenster schließen',

  navigation: 'Navigation',
  back: 'Zurück',
  forward: 'Vorwärts',
  reload: 'Neu laden',
  stop: 'Laden abbrechen',
  address: 'Suchen oder Adresse eingeben',
  notSecure: 'Nicht sicher',
  matchPosition: (current, count) => `${String(current)} von ${String(count)}`,
  noMatches: 'Keine Treffer',
  previousMatch: 'Vorheriger Treffer',
  nextMatch: 'Nächster Treffer',
  extensions: 'Erweiterungen',
  moduleButtons: 'Funktionen',
  addedByProgram: 'wurde von einem anderen Programm auf diesem Computer hinzugefügt.',
  enable: 'Einschalten',
  keepOff: 'Aus lassen',
  remove: 'Entfernen',
  enableExtension: (name) => `${name} einschalten`,
  keepExtensionOff: (name) => `${name} aus lassen`,
  removeExtension: (name) => `${name} entfernen`,
  extensionFailed: 'Das hat nicht geklappt. Versuch es noch einmal.',
  access: {
    may: (actions) => `Kann ${actions}`,
    mayNothing: 'Braucht keinen Zugriff auf Websites oder deine Daten.',
    changeAllSites: 'alle Websites lesen und ändern',
    changeSites: (sites) => `${sites} lesen und ändern`,
    moreSites: (count) => `${String(count)} weitere`,
    useOther: (names) => `${names} nutzen`,
    extensionPermissions: {
      debugPages: 'Seiten über Entwicklerwerkzeuge steuern',
      controlNetwork: 'deine Verbindungen umleiten',
      manageExtensions: 'deine Erweiterungen verwalten',
      talkToPrograms: 'Daten mit Programmen austauschen',
      answerPasskeys: 'Passkey-Anfragen beantworten',
      captureScreen: 'Seiten oder den Bildschirm aufnehmen',
      readHistory: 'sehen, welche Websites du besuchst',
      readClipboard: 'die Zwischenablage lesen',
      writeClipboard: 'die Zwischenablage ändern',
      readLocation: 'deinen Standort sehen',
      changePrivacy: 'Datenschutz-Einstellungen ändern',
      manageDownloads: 'Downloads verwalten',
      manageBookmarks: 'Lesezeichen lesen und ändern',
      readEmailAddress: 'deine E-Mail-Adresse sehen',
      blockContent: 'Inhalte auf Seiten blockieren',
      showNotifications: 'Benachrichtigungen zeigen',
    },
  },

  dangerousWebsite: 'Gefährliche Website',
  threats: {
    phishing:
      'Diese Website ist für Phishing bekannt. Wahrscheinlich ahmt sie eine andere nach, um Passwörter, Kartendaten oder Geld zu stehlen. Meow hat nichts von ihr geladen.',
    malware:
      'Diese Website ist dafür bekannt, Schadsoftware zu verbreiten. Meow hat nichts von ihr geladen.',
    harmful:
      'Diese Website ist für Phishing, Schadsoftware oder Betrug bekannt. Meow hat nichts von ihr geladen.',
  },
  warningSource: (list) =>
    list ? `Gefunden in der Liste „${list}“` : 'Gefunden in einer deiner eigenen Listen',
  leaveWarning: 'Zurück',
  continueAnyway: 'Trotzdem fortfahren',
  continueDuration: (minutes) => {
    if (minutes === null)
      return 'Wenn du fortfährst, warnt Meow erst nach einem Neustart wieder vor dieser Website.';
    const duration = minutes % 60 === 0 ? count(minutes / 60, 'Stunde') : count(minutes, 'Minute');
    return `Wenn du fortfährst, warnt Meow ${duration} lang nicht mehr vor dieser Website.`;
  },

  settings: 'Einstellungen',
  categories: 'Kategorien der Einstellungen',

  appearance: 'Aussehen',
  mode: 'Modus',
  dark: 'Dunkel',
  pitchBlack: 'Tiefschwarz',
  light: 'Hell',

  colorsTitle: 'Farben',
  colorsHint: 'Jeder Modus hat eigene Farben. Änderungen gelten sofort.',
  resetColors: 'Farben zurücksetzen',
  colors: {
    accent: {
      label: 'Akzent',
      description: 'Auswahl, Fokus und Laden',
      choose: 'Akzentfarbe wählen',
      picker: 'Akzentfarbe',
    },
    background: {
      label: 'Hintergrund',
      description: 'Leisten und Seiten von Meow',
      choose: 'Hintergrundfarbe wählen',
      picker: 'Hintergrundfarbe',
    },
    text: {
      label: 'Text',
      description: 'Titel, Adressen und Symbole',
      choose: 'Textfarbe wählen',
      picker: 'Textfarbe',
    },
  },
  presets: {
    bordeaux: 'Bordeaux',
    copper: 'Kupfer',
    moss: 'Moos',
    lagoon: 'Lagune',
    iris: 'Iris',
    orchid: 'Orchidee',
  },
  red: 'Rot',
  green: 'Grün',
  blue: 'Blau',
  colorError: 'Gib # und dann drei oder sechs Zeichen ein (0–9, A–F).',
  contrastWarning:
    'Text und Hintergrund sind sich sehr ähnlich. Wähle Farben mit mehr Abstand, damit alles lesbar bleibt.',

  layout: 'Anordnung',
  tabsHint: 'Als Reihe oben oder als Liste an der Seite',
  top: 'Oben',
  left: 'Links',
  right: 'Rechts',
  addressBar: 'Adressleiste',
  addressBarHint: 'Über die ganze Breite oder kürzer und mittig',
  fullWidth: 'Volle Breite',
  centered: 'Mittig',
  length: 'Länge',

  startTabs: 'Beim Start von Meow',
  startTabsHint:
    'Seiten laden erst, wenn du ihren Tab öffnest. So bremsen viele Tabs den Start nicht.',
  lastTabs: 'Tabs vom letzten Mal',
  loadPinned: 'Angeheftete Tabs nach dem Start laden',
  loadPinnedHint:
    'Sie laden im Hintergrund, sobald die sichtbare Seite fertig ist. So können Mail- und Chat-Seiten dir ohne Klick wieder Mitteilungen schicken.',
  groupWebsites: 'Tabs nach Website gruppieren',
  groupWebsitesHint:
    'Mehrere Tabs derselben Website stehen zusammen. Nur die Website, die du gerade benutzt, ist offen. Die anderen zeigen ihr Symbol und die Zahl ihrer Tabs.',
  avoidDuplicates: 'Offene Tabs wieder zeigen',
  avoidDuplicatesHint:
    'Eine Adresse, die schon offen ist, führt zu ihrem Tab statt zu einem zweiten. Strg oder Cmd + Klick öffnet weiterhin einen neuen Tab.',
  reloadLocal: 'Lokale Seiten neu laden',
  reloadLocalHint:
    'Öffnet ein anderes Programm erneut eine Seite dieses Computers, zum Beispiel localhost, lädt ihr Tab neu. Hast du dort schon etwas eingegeben, bleibt er unverändert.',
  keepClosed: 'Geschlossene Tabs merken',
  keepClosedHint:
    'Du kannst sie auch nach einem Neustart wieder öffnen, mit Strg + Umschalt + T oder auf dem Mac mit Cmd + Umschalt + T. Meow behält nur Titel und Adresse.',
  closedDays: 'Geschlossene Tabs vergessen nach',
  days: 'Tagen',
  closedDaysHint: 'Dann sind sie auch aus „Kürzlich geschlossen“ verschwunden.',

  privacy: 'Datenschutz',
  privacyIntroduction:
    'Meow sendet keine Nutzungsdaten. Änderungen gelten für Seiten, die du ab jetzt öffnest.',
  protection: 'Schutz vor Tracking',
  connections: 'Verbindungen',
  automatic: 'Automatisch',
  ask: 'Fragen',
  custom: 'Eigener',
  off: 'Aus',
  onePerLine: 'Eine Website pro Zeile',
  siteError: (input) => `„${input}“ ist keine Website. Gib sie so ein: example.org.`,
  blockCookies: 'Cookies von Drittanbietern blockieren',
  blockCookiesHint:
    'Andere können dir nicht über mehrere Websites folgen. Du bleibst überall angemeldet.',
  cookieExceptions: 'Erlaubte Cookies von Drittanbietern',
  cookieExceptionsHint: 'Für Websites, die ohne sie nicht funktionieren',
  https: 'Sichere Verbindungen bevorzugen',
  httpsHint:
    'Websites ohne HTTPS öffnet „Automatisch“ trotzdem, bei „Fragen“ wirst du vorher gewarnt.',
  httpExceptions: 'Ohne HTTPS erlaubt',
  httpExceptionsHint: 'Diese Websites öffnen ohne sichere Verbindung.',
  optOut: 'Websites bitten, deine Daten nicht weiterzugeben',
  optOutHint: 'Sendet das Signal „Global Privacy Control“. Gilt nach einem Neustart.',
  localAddresses: 'Deine Adresse im lokalen Netzwerk verbergen',
  localAddressesHint:
    'Websites könnten sie sonst über WebRTC herausfinden, die Technik für Videoanrufe.',
  safeBrowsing: 'Google Safe Browsing',
  safeBrowsingHint:
    'Warnt mit Listen von Google vor gefährlichen Websites. Google sieht deine IP-Adresse und bei einem Verdacht einen Teil einer Prüfsumme, aber nicht die Adresse der Website. Hinter einem Proxy erfährt Google auch, woher du Programme herunterlädst.',
  safeBrowsingUnavailable:
    'Nicht verfügbar, weil diese Version von Meow keinen Schlüssel von Google dafür hat. Meow sendet dafür nichts an Google. Die Listen unter „Gefährliche Websites“ funktionieren auch ohne.',
  secureDns: 'Verschlüsseltes DNS',
  secureDnsHint:
    'Dein Netzwerk kann nicht mitlesen, welche Websites du suchst. „Automatisch“ behält deinen bisherigen Server.',
  dnsServer: 'DNS-Server',
  dnsServerHint: 'Solange keiner eingetragen ist, gilt „Automatisch“.',
  dnsServerError: 'Gib eine Adresse ein, die mit https:// beginnt.',
  preload: 'Seiten vorab laden',
  preloadHint:
    'Vorgeschlagene Links öffnen schneller, ihre Websites werden aber schon vor dem Klick kontaktiert.',
  spelling: 'Rechtschreibung prüfen',
  spellingHint: 'Lädt eventuell ein Wörterbuch von Google. Dein Text bleibt auf diesem Computer.',
  networkSignIn: 'Anmeldeseiten von WLANs finden',
  networkSignInHint: 'Fragt bei Google nach, wenn sichere Seiten nicht laden.',

  ...bookmarks,
  ...mainMenu,
  ...questions,
  ...errorPages,
  ...tabSigns,
  ...websites,
  ...downloads,
  ...history,
  ...search,
  ...addOns,
  ...passwords,
  ...system,

  askExternal: 'Bei Erweiterungen anderer Programme fragen',
  askExternalHint: 'Sie bleiben aus, bis du sie einschaltest, auch wenn Meow nicht fragt.',
  externalExtensions: 'Von anderen Programmen hinzugefügt',
  externalExtensionsHint: 'Eine entfernte Erweiterung kommt nicht von selbst zurück.',
  noExternalExtensions: 'Kein Programm hat eine Erweiterung hinzugefügt.',

  profiles: 'Profile',
  profilesIntroduction:
    'Jedes Profil hat eigene Anmeldungen, Website-Daten, Erweiterungen und Einstellungen, zum Beispiel für die Arbeit.',
  profileNumber: (id: number) => `Profil ${String(id)}`,
  private: 'Privat',
  privateWindow: 'Privates Fenster',
  privatePageHint:
    'Deine Anmeldungen, dein Verlauf, deine Lesezeichen und deine Erweiterungen fehlen hier. Alles ist weg, sobald das letzte private Fenster geschlossen ist. Heruntergeladene Dateien bleiben.',
  privateHint:
    'Ohne deine Anmeldungen, deinen Verlauf, deine Lesezeichen und deine Erweiterungen. Alles ist weg, sobald das letzte private Fenster geschlossen ist. Heruntergeladene Dateien bleiben.',
  openPrivateWindow: 'Privates Fenster öffnen',
  privateWindowHint:
    'Privates Fenster: Alles ist weg, sobald das letzte private Fenster geschlossen ist. Heruntergeladene Dateien bleiben.',
  privateSettingsHint: 'Deine Änderungen gelten, bis das letzte private Fenster geschlossen ist.',
  currentProfile: (name: string) => `Profil: ${name}`,
  newProfile: 'Neues Profil',
  manageProfiles: 'Profile verwalten',
  chooseProfile: 'Profil wählen',
  thisWindow: 'Dieses Fenster',
  open: 'Öffnen',
  openProfile: (name: string) => `${name} öffnen`,
  edit: 'Bearbeiten',
  editProfile: (name: string) => `${name} bearbeiten`,
  delete: 'Löschen',
  deleteProfile: (name: string) => `${name} löschen`,
  deleteQuestion: (name: string) => `„${name}“ löschen?`,
  deleteLoss:
    'Alles in diesem Profil wird von diesem Computer entfernt: Anmeldungen, Cookies und andere Website-Daten, Erweiterungen mit ihren Daten und Einstellungen. Heruntergeladene Dateien bleiben.',
  deleteWarning:
    'Seine offenen Fenster schließen ohne Rückfrage, nicht gespeicherter Text auf Seiten geht verloren. Das lässt sich nicht rückgängig machen.',
  deleteForever: 'Profil löschen',
  profileName: 'Name',
  profileNameHint: 'Ohne Namen bekommt das Profil eine Nummer.',
  profileMark: 'Zeichen',
  letter: 'Anfangsbuchstabe',
  symbols: {
    briefcase: 'Aktentasche',
    house: 'Haus',
    book: 'Buch',
    bag: 'Einkaufstasche',
    gamepad: 'Gamecontroller',
    heart: 'Herz',
    star: 'Stern',
    cat: 'Katze',
  },
  profileColor: 'Farbe',
  noColor: 'Keine Farbe',
  ownColor: 'Eigene Farbe',
  ownColorHint: 'Wähle eine beliebige Farbe für das Zeichen.',
  profilePreview: 'Vorschau',
  create: 'Erstellen',
  save: 'Speichern',
  cancel: 'Abbrechen',
  firstProfile: 'Profil beim Start',
  firstProfileHint: 'Bei „Fragen“ wählst du bei jedem Start von Meow in einem kleinen Fenster.',
  lastUsed: 'Letztes',
  alwaysSame: 'Festes',
  fixedProfile: 'Starten mit',
  fixedProfileHint: 'Öffnet sich, egal welches Profil du zuletzt benutzt hast.',
  profileButton: 'Profil-Knopf',
  profileButtonHint:
    'Automatisch zeigt ihn, sobald du ein zweites Profil hast. Das Menü öffnet sich auch mit Strg + Umschalt + M, auf einem Mac mit Cmd + Umschalt + M.',
  always: 'Immer',
  never: 'Nie',

  language: 'Sprache',
  languageHint: '„System“ richtet sich nach der Sprache deines Computers.',
  systemLanguage: 'System',

  updates: 'Updates',
  update: 'Update',
  updateNow: 'Jetzt aktualisieren',
  updateIsAvailable: (version) => `Meow ${version} ist verfügbar`,
  updateIsReady: (version) => `Meow ${version} ist bereit`,
  updateInBackground: 'Du kannst währenddessen weitersurfen',
  restartKeepsTabs: 'Fenster und Tabs kommen nach dem Neustart wieder',
  restartClosesPrivateWindow: 'Tabs kommen nach dem Neustart wieder, das private Fenster nicht',
  updateNotice: 'Neue Version von Meow',
  updateSteps: {
    checkForUpdate: 'Jetzt suchen',
    installUpdate: 'Herunterladen',
    restartToUpdate: 'Jetzt neu starten',
  },
  lastDownloadFailed: 'Letzter Download fehlgeschlagen',
  checkingForUpdate: 'Meow sucht nach einer neuen Version …',
  noUpdate: 'Es gibt keine neuere Version.',
  updateAvailable: (version) => `Meow ${version} ist verfügbar.`,
  updateDownloading: (version) => `Meow ${version} wird heruntergeladen. Du kannst weitersurfen.`,
  updateReady: (version) =>
    `Meow ${version} ist bereit und startet, wenn du Meow das nächste Mal öffnest.`,
  checkFailed:
    'Meow konnte nicht nach einer neuen Version suchen. Prüfe deine Verbindung und versuche es noch einmal.',
  updateFailed: (version) =>
    `Meow ${version} ließ sich nicht herunterladen. Prüfe deine Verbindung und versuche es noch einmal.`,
  updateObstacles: {
    system:
      'Meow aktualisiert sich auf diesem System nicht selbst. Installiere neue Versionen selbst.',
    notInstalled:
      'Dieses Meow aktualisiert sich nicht selbst, weil es nicht mit dem Installer eingerichtet wurde.',
    noAccess:
      'Meow kann sich nicht aktualisieren, weil es den Ordner nicht ändern kann, in dem es installiert ist.',
    noKey:
      'Dieses Meow aktualisiert sich nicht selbst, weil ihm der Schlüssel fehlt, der die Herkunft neuer Versionen beweist.',
  },
  updateMode: 'Neue Versionen',
  updateModeHint:
    'Automatisch lädt sie herunter, während du surfst. Bei „Nur melden“ startest du den Download selbst.',
  notifyOnly: 'Nur melden',
  updateChannel: 'Kanal',
  updateChannelHint:
    'Beta bekommt neue Versionen zuerst, zum Testen. Wechselst du zurück zu Stable, behält Meow seine Version, bis Stable aufgeholt hat.',
  stable: 'Stable',
  beta: 'Beta',
  checkInterval: 'Nach neuen Versionen suchen alle',
  checkIntervalHint: 'Meow sucht außerdem kurz nach jedem Start.',
  speedLimit: 'Tempolimit für Downloads',
  speedLimitHint: 'Lässt den Rest deiner Verbindung für Websites frei. 0 heißt kein Limit.',

  buttonInToolbar: 'Knopf in der Symbolleiste',
  resetSettings: 'Einstellungen zurücksetzen',
  undoReset: 'Zurücksetzen rückgängig machen',
  oneEntryPerLine: 'Eine Angabe pro Zeile',
  chooseColor: (setting) => `Farbe für ${setting} wählen`,
  decrease: (setting) => `${setting} verringern`,
  increase: (setting) => `${setting} erhöhen`,
};

function count(value: number, unit: string): string {
  return `${String(value)} ${unit}${value === 1 ? '' : 'n'}`;
}
