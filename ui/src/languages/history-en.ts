export const history = {
  history: 'History',
  searchHistory: 'Search history',
  clearSearch: 'Clear search',
  today: 'Today',
  yesterday: 'Yesterday',
  showAllClosed: (count: number) => `Show all ${String(count)}`,
  removePage: (name: string) => `Remove ${name}`,
  noHistory: 'Pages you visit appear here.',
  noPagesFound: 'No pages found.',
  noGuestHistory: 'Meow keeps no history of guest windows.',

  browsingData: 'Browsing data',
  browsingDataHint: 'History, cookies and files that websites keep on this computer',
  clearData: 'Clear…',
  clearBrowsingData: 'Clear browsing data',
  timeSpan: 'Time span',
  lastHour: 'Last hour',
  lastDay: 'Last 24 hours',
  lastWeek: 'Last 7 days',
  all: 'All',
  /** `count` is null until it is known. */
  historyData: (count: number | null) => {
    if (count === null) return 'Also closed tabs, earlier searches and suggestions';
    const pages = count === 1 ? '1 page' : `${count ? String(count) : 'No'} pages`;
    return `${pages}, also closed tabs, earlier searches and suggestions`;
  },
  cookies: 'Cookies and website data',
  cookiesHint: 'Signs you out of most websites',
  cache: 'Cached files',
  /** `size` is null until it is known. It is the size of all files, also if only some are cleared. */
  cacheData: (size: string | null, isPart: boolean) => {
    if (size === null) return 'Pages load a little slower the next time';
    return `${isPart ? 'Up to ' : ''}${size}, pages load a little slower the next time`;
  },
  downloadList: 'Download list',
  downloadListHint: 'The files themselves stay',
  clear: 'Clear',
  clearing: 'Clearing…',
  dataCleared: 'The browsing data is cleared.',
  dataNotCleared: 'Not everything could be cleared. Try it again.',
};
