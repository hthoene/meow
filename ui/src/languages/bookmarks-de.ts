import type { bookmarks as english } from './bookmarks-en.ts';

export const bookmarks: typeof english = {
  bookmarks: 'Lesezeichen',
  bookmarkButton: (isSaved) =>
    isSaved ? 'Lesezeichen: Diese Seite ist gespeichert' : 'Lesezeichen',
  addPage: 'Diese Seite hinzufügen',
  editPage: 'Diese Seite bearbeiten',
  noBookmarks: 'Noch keine Lesezeichen',
  emptyFolder: 'Dieser Ordner ist leer',
  editBookmark: (name) => `${name} bearbeiten`,
  removeBookmark: (name) => `${name} entfernen`,
  removeFolder: (name) => `„${name}“ mit allem darin entfernen?`,
  bookmarkName: 'Name',
  bookmarkFolder: 'Ordner',
  newFolder: 'Neuer Ordner …',
  newFolderName: 'Name des neuen Ordners',
  done: 'Fertig',
  moreBookmarks: 'Weitere Lesezeichen',
  noBarBookmarks: 'Hier erscheinen Seiten, die du speicherst.',
  bookmarksBar: 'Lesezeichenleiste',
  bookmarksBarHint:
    'Zeigt deine Lesezeichen unter der Adressleiste. Das geht auch mit Strg + Umschalt + B oder auf dem Mac mit Cmd + Umschalt + B.',
};
