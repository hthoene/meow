/** The texts every language has to provide. */
export type Texts = typeof en;

export const en = {
  /** How the language calls itself. */
  languageName: 'English',

  tabs: 'Tabs',
  newTab: 'New tab',
  closeTab: (title: string) => `Close ${title}`,
  tabMoved: (title: string, position: number, count: number) =>
    `${title} is now tab ${String(position)} of ${String(count)}`,
  sideWidth: 'Width of the tab list',
  sideWidthHelp: 'Drag or use the arrow keys to resize. Double-click or press Enter to reset.',
  pixels: (count: number) => `${String(count)} pixels`,

  window: 'Window',
  minimize: 'Minimize',
  maximize: 'Maximize',
  restore: 'Restore',
  closeWindow: 'Close window',

  navigation: 'Navigation',
  back: 'Back',
  forward: 'Forward',
  reload: 'Reload',
  stop: 'Stop loading',
  address: 'Search or enter address',
  notSecure: 'Not secure',
  extensions: 'Extensions',
  settings: 'Settings',

  appearance: 'Appearance',
  mode: 'Mode',
  dark: 'Dark',
  pitchBlack: 'Pitch black',
  light: 'Light',

  colorsTitle: 'Colours',
  colorsHint: 'Each mode keeps its own colours. Changes apply immediately.',
  resetColors: 'Reset colours',
  colors: {
    accent: {
      label: 'Accent',
      description: 'Selected items, focus and loading',
      choose: 'Choose accent colour',
      picker: 'Accent colour',
    },
    background: {
      label: 'Background',
      description: 'Bars and pages of Meow',
      choose: 'Choose background colour',
      picker: 'Background colour',
    },
    text: {
      label: 'Text',
      description: 'Titles, addresses and icons',
      choose: 'Choose text colour',
      picker: 'Text colour',
    },
  },
  presets: {
    bordeaux: 'Bordeaux',
    copper: 'Copper',
    moss: 'Moss',
    lagoon: 'Lagoon',
    iris: 'Iris',
    orchid: 'Orchid',
  },
  red: 'Red',
  green: 'Green',
  blue: 'Blue',
  colorError: 'Use # followed by three or six digits (0–9, A–F).',
  contrastWarning:
    'Text and background are close to each other. Choose colours further apart to keep it readable.',

  layout: 'Layout',
  tabsHint: 'In a row at the top or as a list at the side',
  top: 'Top',
  left: 'Left',
  right: 'Right',
  addressBar: 'Address bar',
  addressBarHint: 'Across the window or shorter and centred',
  fullWidth: 'Full width',
  centered: 'Centred',
  length: 'Length',

  language: 'Language',
  languageHint: '“System” follows the language of your computer.',
  systemLanguage: 'System',
};
