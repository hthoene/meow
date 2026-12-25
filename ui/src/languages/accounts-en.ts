export const accounts = {
  accountsOn: (site: string): string => `Accounts on ${site}`,
  currentAccount: (name: string): string => `Account: ${name}`,
  pausedAccount: (name: string): string => `Account: ${name}, not open now`,
  useAnotherAccount: 'Use another account',
  addAccount: 'Add account',
  addAccountHint: (site: string): string =>
    `You sign in to ${site} once more. Bookmarks, history, extensions and passwords stay the same.`,
  editAccount: 'Edit account',
  editAccountNamed: (name: string): string => `Edit ${name}`,
  /** What an account is called until the user finds something better. */
  accountNumber: (number: number): string => `Account ${String(number)}`,
  accountName: 'Name',
  firstAccountName: 'Name of the account in use',
  newAccountName: 'Name of the new account',
  add: 'Add',
  removeAccount: 'Remove account',
  removeAccountHint: (name: string, site: string, first: string): string =>
    `Meow forgets that ${name} is signed in to ${site}, and its tabs change to ${first}. The account on the website stays.`,
  noNotifications: 'No notifications',
  replacesAccount: (name: string): string => `Replaces ${name}`,
  opensAccount: 'Opens now',
  mayNeedSignIn: 'After a switch, you may have to sign in again',
  accountPaused: (name: string): string => `${name} is paused`,
  openInstead: (name: string, site: string): string => `${name} is open on ${site} instead.`,
  anotherOpenInstead: 'Another account is open on this website instead.',
  switchToAccount: (name: string): string => `Switch to ${name}`,
  accountSwitchFailed: (name: string): string => `Could not switch to ${name}`,
};
