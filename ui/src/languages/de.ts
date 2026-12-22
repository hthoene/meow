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

  language: 'Sprache',
  languageHint: '„System“ richtet sich nach der Sprache deines Computers.',
  systemLanguage: 'System',
};
