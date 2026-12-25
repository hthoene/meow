import type { accounts as english } from './accounts-en.ts';

export const accounts: typeof english = {
  accountsOn: (site) => `Konten bei ${site}`,
  currentAccount: (name) => `Konto: ${name}`,
  pausedAccount: (name) => `Konto: ${name}, gerade nicht offen`,
  useAnotherAccount: 'Anderes Konto verwenden',
  addAccount: 'Konto hinzufügen',
  addAccountHint: (site) =>
    `Du meldest dich bei ${site} ein weiteres Mal an. Lesezeichen, Verlauf, Erweiterungen und Passwörter bleiben gleich.`,
  editAccount: 'Konto bearbeiten',
  editAccountNamed: (name) => `${name} bearbeiten`,
  accountNumber: (number) => `Konto ${String(number)}`,
  accountName: 'Name',
  firstAccountName: 'Name des bisherigen Kontos',
  newAccountName: 'Name des neuen Kontos',
  add: 'Hinzufügen',
  removeAccount: 'Konto entfernen',
  removeAccountHint: (name, site, first) =>
    `Meow vergisst die Anmeldung von ${name} bei ${site}, und die Tabs wechseln zu ${first}. Das Konto auf der Website bleibt.`,
  noNotifications: 'Keine Mitteilungen',
  replacesAccount: (name) => `Löst ${name} ab`,
  opensAccount: 'Wird geöffnet',
  mayNeedSignIn: 'Nach einem Wechsel musst du dich vielleicht neu anmelden',
  accountPaused: (name) => `${name} ist pausiert`,
  openInstead: (name, site) => `Bei ${site} ist gerade ${name} offen.`,
  anotherOpenInstead: 'Bei dieser Website ist gerade ein anderes Konto offen.',
  switchToAccount: (name) => `Zu ${name} wechseln`,
  accountSwitchFailed: (name) => `Wechsel zu ${name} nicht möglich`,
};
