import type { Texts } from './en.ts';

export const de: Texts = {
  languageName: 'Deutsch',

  tabs: 'Tabs',
  newTab: 'Neuer Tab',
  closeTab: (title) => `${title} schließen`,
  tabMoved: (title: string, position: number, count: number) =>
    `${title} ist jetzt Tab ${String(position)} von ${String(count)}`,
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
  extensions: 'Erweiterungen',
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
    'Bietet derzeit keinen Schutz, weil Google Meow die Listen nicht gibt. Eingeschaltet fragt Meow trotzdem regelmäßig bei Google danach. Lädst du ein Programm herunter, erfährt Google außerdem Angaben wie dessen Adresse, die Websites auf dem Weg dorthin und die Prüfsumme.',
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

  language: 'Sprache',
  languageHint: '„System“ richtet sich nach der Sprache deines Computers.',
  systemLanguage: 'System',

  resetSettings: 'Einstellungen zurücksetzen',
  undoReset: 'Zurücksetzen rückgängig machen',
  oneEntryPerLine: 'Eine Angabe pro Zeile',
  chooseColor: (setting) => `Farbe für ${setting} wählen`,
  decrease: (setting) => `${setting} verringern`,
  increase: (setting) => `${setting} erhöhen`,
};
