import type { history as english } from './history-en.ts';

export const history: typeof english = {
  history: 'Verlauf',
  searchHistory: 'Verlauf durchsuchen',
  clearSearch: 'Suche leeren',
  today: 'Heute',
  yesterday: 'Gestern',
  showAllClosed: (count) => `Alle ${String(count)} anzeigen`,
  removePage: (name) => `${name} entfernen`,
  noHistory: 'Hier erscheinen Seiten, die du besuchst.',
  noPagesFound: 'Keine Seiten gefunden.',
  noGuestHistory: 'Von Gastfenstern behält Meow keinen Verlauf.',

  browsingData: 'Browserdaten',
  browsingDataHint: 'Verlauf, Cookies und Dateien, die Websites auf diesem Computer ablegen',
  clearData: 'Löschen …',
  clearBrowsingData: 'Browserdaten löschen',
  timeSpan: 'Zeitraum',
  lastHour: 'Letzte Stunde',
  lastDay: '24 Stunden',
  lastWeek: '7 Tage',
  all: 'Alles',
  historyData: (count) => {
    if (count === null) return 'Auch geschlossene Tabs, frühere Suchen und Vorschläge';
    const pages = count === 1 ? '1 Seite' : `${count ? String(count) : 'Keine'} Seiten`;
    return `${pages}, auch geschlossene Tabs, frühere Suchen und Vorschläge`;
  },
  cookies: 'Cookies und Websitedaten',
  cookiesHint: 'Meldet dich bei den meisten Websites ab',
  cache: 'Zwischengespeicherte Dateien',
  cacheData: (size, isPart) => {
    if (size === null) return 'Seiten laden beim nächsten Mal etwas langsamer';
    return `${isPart ? 'Bis zu ' : ''}${size}, Seiten laden beim nächsten Mal etwas langsamer`;
  },
  downloadList: 'Download-Liste',
  downloadListHint: 'Die Dateien selbst bleiben',
  clear: 'Löschen',
  clearing: 'Löscht …',
  dataCleared: 'Die Browserdaten sind gelöscht.',
  dataNotCleared: 'Nicht alles ließ sich löschen. Versuche es noch einmal.',
};
