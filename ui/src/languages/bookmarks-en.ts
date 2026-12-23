export const bookmarks = {
  bookmarks: 'Bookmarks',
  bookmarkButton: (isSaved: boolean): string =>
    isSaved ? 'Bookmarks: this page is saved' : 'Bookmarks',
  addPage: 'Add this page',
  editPage: 'Edit this page',
  noBookmarks: 'No bookmarks yet',
  emptyFolder: 'This folder is empty',
  editBookmark: (name: string) => `Edit ${name}`,
  removeBookmark: (name: string) => `Remove ${name}`,
  removeFolder: (name: string) => `Remove “${name}” with everything in it?`,
  bookmarkName: 'Name',
  bookmarkFolder: 'Folder',
  newFolder: 'New folder…',
  newFolderName: 'Name of the new folder',
  done: 'Done',
  moreBookmarks: 'More bookmarks',
  noBarBookmarks: 'Pages you save appear here.',
  bookmarksBar: 'Bookmarks bar',
  bookmarksBarHint:
    'Shows your bookmarks below the address bar. You can also press Ctrl + Shift + B, or Cmd + Shift + B on a Mac.',
};
