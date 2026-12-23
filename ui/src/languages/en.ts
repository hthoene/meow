import { addOns } from './add-ons-en.ts';
import { bookmarks } from './bookmarks-en.ts';
import { downloads } from './downloads-en.ts';
import { errorPages } from './error-pages-en.ts';
import { history } from './history-en.ts';
import { mainMenu } from './main-menu-en.ts';
import { passwords } from './passwords-en.ts';
import { questions } from './questions-en.ts';
import { search } from './search-en.ts';
import { system } from './system-en.ts';
import { tabSigns } from './tab-signs-en.ts';
import { websites } from './websites-en.ts';

/** The texts every language has to provide. */
export type Texts = typeof en;

export const en = {
  /** How the language calls itself. */
  languageName: 'English',

  tabs: 'Tabs',
  newTab: 'New tab',
  closeTab: (title: string) => `Close ${title}`,
  tabGroup: (name: string, count: number) => `${name}, ${String(count)} tabs`,
  tabsTidied: (count: number) =>
    count === 1 ? '1 unused tab closed' : `${String(count)} unused tabs closed`,
  undo: 'Undo',
  tabMoved: (title: string, position: number, count: number) =>
    `${title} is now tab ${String(position)} of ${String(count)}`,
  close: 'Close',
  pinTab: 'Pin',
  unpinTab: 'Unpin',
  duplicateTab: 'Duplicate',
  closeOtherTabs: 'Close other tabs',
  closeTabsAfter: 'Close the tabs after this one',
  reopenTab: 'Reopen closed tab',
  recentlyClosed: 'Recently closed',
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
  matchPosition: (current: number, count: number) => `${String(current)} of ${String(count)}`,
  noMatches: 'No matches',
  previousMatch: 'Previous match',
  nextMatch: 'Next match',
  extensions: 'Extensions',
  moduleButtons: 'Features',
  addedByProgram: 'was added by another program on this computer.',
  enable: 'Enable',
  keepOff: 'Keep off',
  remove: 'Remove',
  enableExtension: (name: string) => `Enable ${name}`,
  keepExtensionOff: (name: string) => `Keep ${name} off`,
  removeExtension: (name: string) => `Remove ${name}`,
  extensionFailed: 'That did not work. Try again.',
  access: {
    may: (actions: string) => `Can ${actions}`,
    mayNothing: 'Needs no access to websites or your data.',
    changeAllSites: 'read and change every website',
    changeSites: (sites: string) => `read and change ${sites}`,
    moreSites: (count: number) => `${String(count)} more`,
    useOther: (names: string) => `use ${names}`,
    extensionPermissions: {
      debugPages: 'control pages through developer tools',
      controlNetwork: 'redirect your connections',
      manageExtensions: 'manage your extensions',
      talkToPrograms: 'exchange data with programs',
      answerPasskeys: 'answer passkey requests',
      captureScreen: 'record pages or the screen',
      readHistory: 'see which websites you visit',
      readClipboard: 'read the clipboard',
      writeClipboard: 'change the clipboard',
      readLocation: 'see your location',
      changePrivacy: 'change privacy settings',
      manageDownloads: 'manage downloads',
      manageBookmarks: 'read and change bookmarks',
      readEmailAddress: 'see your email address',
      blockContent: 'block content on pages',
      showNotifications: 'show notifications',
    },
  },

  dangerousWebsite: 'Dangerous website',
  threats: {
    phishing:
      'This website is known for phishing. It probably imitates another one to steal passwords, card details or money. Meow has not loaded anything from it.',
    malware:
      'This website is known for spreading malicious programs. Meow has not loaded anything from it.',
    harmful:
      'This website is known for phishing, malware or fraud. Meow has not loaded anything from it.',
  },
  warningSource: (list: string) =>
    list ? `Found in the list “${list}”` : 'Found in one of your own lists',
  leaveWarning: 'Go back',
  continueAnyway: 'Continue anyway',
  continueDuration: (minutes: number | null) => {
    if (minutes === null)
      return 'If you continue, Meow does not warn you about this website again until you restart it.';
    const duration = minutes % 60 === 0 ? count(minutes / 60, 'hour') : count(minutes, 'minute');
    return `If you continue, Meow does not warn you about this website again for ${duration}.`;
  },

  settings: 'Settings',
  categories: 'Categories of settings',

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

  startTabs: 'When Meow starts',
  startTabsHint: 'Pages load once you open their tab, so many tabs do not slow down the start.',
  lastTabs: 'Tabs from last time',
  loadPinned: 'Load pinned tabs after the start',
  loadPinnedHint:
    'They load in the background once the visible page is ready. Mail and chat pages can then notify you again without a click.',
  groupWebsites: 'Group tabs by website',
  groupWebsitesHint:
    'Several tabs of the same website stand together. Only the website you are using is open, the others show their icon and how many tabs they have.',
  avoidDuplicates: 'Show open tabs again',
  avoidDuplicatesHint:
    'An address that is already open leads to its tab instead of a second one. Ctrl or Cmd + click still opens a new tab.',
  reloadLocal: 'Reload local pages',
  reloadLocalHint:
    'When another program opens a page of this computer again, such as localhost, its tab reloads. It stays as it is if you started to type something.',
  keepClosed: 'Remember closed tabs',
  keepClosedHint:
    'You can also reopen them after a restart, with Ctrl + Shift + T or Cmd + Shift + T on a Mac. Meow only keeps their title and address.',
  closedDays: 'Forget closed tabs after',
  days: 'days',
  closedDaysHint: 'Then they are also gone from “Recently closed”.',

  privacy: 'Privacy',
  privacyIntroduction: 'Meow sends no usage data. Changes apply to pages you open from now on.',
  protection: 'Protection from tracking',
  connections: 'Connections',
  automatic: 'Automatic',
  ask: 'Ask',
  custom: 'Custom',
  off: 'Off',
  onePerLine: 'One website per line',
  siteError: (input: string) => `“${input}” is not a website. Enter it like example.org.`,
  blockCookies: 'Block third-party cookies',
  blockCookiesHint: 'Stops others from following you across websites. You stay signed in.',
  cookieExceptions: 'Allowed third-party cookies',
  cookieExceptionsHint: 'For websites that do not work without them',
  https: 'Prefer secure connections',
  httpsHint: 'For websites without HTTPS, Automatic opens them and Ask warns you first.',
  httpExceptions: 'Allowed without HTTPS',
  httpExceptionsHint: 'These websites open without a secure connection.',
  optOut: 'Ask websites not to sell or share your data',
  optOutHint: 'Sends the Global Privacy Control signal. Takes effect after a restart.',
  localAddresses: 'Hide your address in the local network',
  localAddressesHint: 'Websites could otherwise find it out through WebRTC, made for video calls.',
  safeBrowsing: 'Google Safe Browsing',
  safeBrowsingHint:
    'Warns about dangerous websites with lists from Google. Google sees your IP address and, if a website looks suspicious, part of a checksum, but not its address. Behind a proxy, it also learns where you download programs.',
  safeBrowsingUnavailable:
    'Not available, because this build of Meow has no key from Google for it. Meow sends nothing to Google for it. The lists under “Dangerous websites” work without it.',
  secureDns: 'Encrypted DNS',
  secureDnsHint:
    'Your network cannot read which websites you look up. Automatic keeps your usual server.',
  dnsServer: 'DNS server',
  dnsServerHint: 'Until you enter one, Automatic applies.',
  dnsServerError: 'Enter an address that starts with https://.',
  preload: 'Preload pages',
  preloadHint: 'Opens suggested links faster, but contacts their websites before you click.',
  spelling: 'Check spelling',
  spellingHint: 'May load a dictionary from Google. Your text stays on this computer.',
  networkSignIn: 'Find sign-in pages of Wi-Fi networks',
  networkSignInHint: 'Asks Google when secure pages do not load.',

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

  askExternal: 'Ask about extensions from other programs',
  askExternalHint: 'They stay off until you enable them, even if Meow does not ask.',
  externalExtensions: 'Added by other programs',
  externalExtensionsHint: 'A removed extension does not come back on its own.',
  noExternalExtensions: 'No program has added an extension.',

  profiles: 'Profiles',
  profilesIntroduction:
    'Each profile has its own logins, website data, extensions and settings, for example for work.',
  profileNumber: (id: number) => `Profile ${String(id)}`,
  private: 'Private',
  privateWindow: 'Private window',
  privatePageHint:
    'Your logins, history, bookmarks and extensions are not here. Everything is gone once the last private window is closed. Downloaded files stay.',
  privateHint:
    'Without your logins, history, bookmarks and extensions. Everything is gone once the last private window is closed. Downloaded files stay.',
  openPrivateWindow: 'Open private window',
  privateWindowHint:
    'Private window: Everything is gone once the last private window is closed. Downloaded files stay.',
  privateSettingsHint: 'Your changes apply until the last private window is closed.',
  currentProfile: (name: string) => `Profile: ${name}`,
  newProfile: 'New profile',
  manageProfiles: 'Manage profiles',
  chooseProfile: 'Choose a profile',
  thisWindow: 'This window',
  open: 'Open',
  openProfile: (name: string) => `Open ${name}`,
  edit: 'Edit',
  editProfile: (name: string) => `Edit ${name}`,
  delete: 'Delete',
  deleteProfile: (name: string) => `Delete ${name}`,
  deleteQuestion: (name: string) => `Delete “${name}”?`,
  deleteLoss:
    'Everything in this profile is removed from this computer: logins, cookies and other website data, extensions with their data, and settings. Downloaded files stay.',
  deleteWarning:
    'Its open windows close without asking, so unsaved text on pages is lost. This cannot be undone.',
  deleteForever: 'Delete profile',
  profileName: 'Name',
  profileNameHint: 'Without a name, the profile gets a number.',
  profileMark: 'Mark',
  letter: 'First letter',
  symbols: {
    briefcase: 'Briefcase',
    house: 'House',
    book: 'Book',
    bag: 'Shopping bag',
    gamepad: 'Game controller',
    heart: 'Heart',
    star: 'Star',
    cat: 'Cat',
  },
  profileColor: 'Colour',
  noColor: 'No colour',
  ownColor: 'Own colour',
  ownColorHint: 'Choose any colour for the mark.',
  profilePreview: 'Preview',
  create: 'Create',
  save: 'Save',
  cancel: 'Cancel',
  firstProfile: 'Profile at the start',
  firstProfileHint: 'Ask lets you choose in a small window each time Meow starts.',
  lastUsed: 'Last used',
  alwaysSame: 'Always the same',
  fixedProfile: 'Start with',
  fixedProfileHint: 'Opens no matter which profile you used last.',
  profileButton: 'Profile button',
  profileButtonHint:
    'Automatic shows it as soon as you have a second profile. The menu also opens with Ctrl + Shift + M, or Cmd + Shift + M on a Mac.',
  always: 'Always',
  never: 'Never',

  language: 'Language',
  languageHint: '“System” follows the language of your computer.',
  systemLanguage: 'System',

  updates: 'Updates',
  update: 'Update',
  updateNow: 'Update now',
  updateIsAvailable: (version: string) => `Meow ${version} is available`,
  updateIsReady: (version: string) => `Meow ${version} is ready`,
  updateInBackground: 'You can go on browsing meanwhile',
  restartKeepsTabs: 'Your windows and tabs come back after a restart',
  restartClosesPrivateWindow: 'Your tabs come back after a restart, the private window does not',
  updateNotice: 'New version of Meow',
  updateSteps: {
    checkForUpdate: 'Check now',
    installUpdate: 'Download',
    restartToUpdate: 'Restart now',
  },
  lastDownloadFailed: 'The last download failed',
  checkingForUpdate: 'Looking for a new version …',
  noUpdate: 'There is no newer version.',
  updateAvailable: (version: string) => `Meow ${version} is available.`,
  updateDownloading: (version: string) =>
    `Meow ${version} is being downloaded. You can go on browsing.`,
  updateReady: (version: string) =>
    `Meow ${version} is ready and starts the next time you open Meow.`,
  checkFailed: 'Meow could not look for a new version. Check your connection and try again.',
  updateFailed: (version: string) =>
    `Meow ${version} could not be downloaded. Check your connection and try again.`,
  updateObstacles: {
    system: 'Meow does not update itself on this system. Install new versions yourself.',
    notInstalled: 'This Meow does not update itself, because it did not come from the installer.',
    noAccess: 'Meow cannot update itself, because it cannot change the folder it is installed in.',
    noKey:
      'This Meow does not update itself, because it was built without the key that proves where new versions come from.',
  },
  updateMode: 'New versions',
  updateModeHint:
    'Automatic downloads them while you browse. Notify only lets you start the download.',
  notifyOnly: 'Notify only',
  updateChannel: 'Channel',
  updateChannelHint:
    'Beta gets new versions first, for testing. If you go back to Stable, Meow keeps its version until Stable catches up.',
  stable: 'Stable',
  beta: 'Beta',
  checkInterval: 'Look for new versions every',
  checkIntervalHint: 'Meow also looks shortly after each start.',
  speedLimit: 'Speed limit for downloads',
  speedLimitHint: 'Leaves the rest of your connection to websites. 0 means no limit.',

  buttonInToolbar: 'Button in the toolbar',
  resetSettings: 'Reset settings',
  undoReset: 'Undo reset',
  oneEntryPerLine: 'One per line',
  chooseColor: (setting: string) => `Choose colour for ${setting}`,
  decrease: (setting: string) => `Decrease ${setting}`,
  increase: (setting: string) => `Increase ${setting}`,
};

function count(value: number, unit: string): string {
  return `${String(value)} ${unit}${value === 1 ? '' : 's'}`;
}
