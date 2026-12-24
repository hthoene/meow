/** The texts about bookmarks, history and passwords from another browser. */
export const imports = {
  savePasswords: 'Offer to save passwords',
  savePasswordsHint:
    'Meow asks after you sign in to a website. Turn this off if a password manager already does.',
  importData: 'Import from another browser',
  importDataHint: 'Copies bookmarks, history and passwords. The other browser stays as it is.',
  importOpen: 'Import…',
  importFrom: 'Browser',
  importSource: (browser: string, profile: string) => `${browser} – ${profile}`,
  noOtherBrowser:
    'Meow found no other browser on this computer. You can still import a file with passwords.',
  passwords: 'Passwords',
  importBookmarksHint: 'Only the ones that Meow does not have yet.',
  importHistoryHint: 'Pages from the last 90 days.',
  importPasswordsHint: 'Browsers only hand them out as a file.',
  /** What to do for the file. Without an address, the browser is not known. */
  exportSteps: {
    chromium: (address: string, browser: string) => [
      `Open ${address} in ${browser}.`,
      'Choose “Export passwords” or “Download file” and save the file.',
      'Choose this file here.',
    ],
    edge: (address: string) => [
      `Open ${address} in Edge.`,
      'Open the menu “…” next to “Passwords”, choose “Export passwords” and save the file.',
      'Choose this file here.',
    ],
    firefox: (address: string) => [
      `Open ${address} in Firefox.`,
      'Open the menu “…” there, choose “Export Passwords…” and save the file.',
      'Choose this file here.',
    ],
    unknown: () => [
      'Export the passwords as a CSV file in the other browser.',
      'Choose this file here.',
    ],
  },
  chooseFile: 'Choose file…',
  noFileChosen: 'No file chosen',
  importStart: 'Import',
  importing: 'Importing…',
  importFinished: 'Import finished',
  imported: (added: number, kept: number, leftOut: number) => {
    const parts = [added === 0 ? 'Nothing new' : `${number(added)} imported`];
    if (kept > 0) parts.push(`${number(kept)} already there`);
    if (leftOut > 0) parts.push(`${number(leftOut)} that Meow cannot use`);
    return parts.join(', ');
  },
  passwordsImported: (added: number, kept: number, leftOut: number) => {
    const parts = [added === 0 ? 'Nothing new' : `${number(added)} saved in Meow`];
    if (kept > 0) parts.push(`${number(kept)} kept because Meow has another password`);
    if (leftOut > 0) parts.push(`${number(leftOut)} that Meow cannot use`);
    return parts.join(', ');
  },
  importProblems: {
    unreadable: 'Meow could not read them. Close the other browser and try again.',
    damaged: 'The other browser’s file is damaged.',
    tooLarge: 'The other browser’s file is too large.',
    notStored: 'Meow could not save them. Check whether the disk is full, then try again.',
  },
  passwordFileProblems: {
    unreadable: 'Meow could not read the file. Choose it again.',
    damaged: 'This is no file with passwords. Export it again and choose the CSV file.',
    tooLarge: 'The file is too large. It can have 3,000 passwords and 1,000 KB.',
    notStored: 'Meow could not save them. Try again.',
  },
  deleteFile: 'Delete the file with your passwords now',
  deleteFileHint: (name: string) =>
    `Everyone who can open “${name}” can read all passwords in it. Empty the recycle bin as well.`,
};

function number(count: number): string {
  return count.toLocaleString('en');
}
