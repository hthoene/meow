import type { HistoryList, PageVisit, SettingsPlace, UiCommand, UiEvent } from '../src/protocol.ts';

const MINUTE = 60_000;
const PAGES: [title: string, url: string, minutesAgo: number][] = [
  ['Night trains across Europe', 'https://railguide.example/night-trains', 4],
  ['Seat map', 'https://railguide.example/seats', 12],
  ['Sourdough for beginners', 'https://bakehouse.example/recipes/sourdough', 90],
  ['Constellations in December', 'https://sky.example/december', 200],
  ['Ferry timetable', 'https://harbour.example/timetable', 1500],
  ['Night train from Berlin to Vienna', 'https://railguide.example/berlin-vienna', 1520],
  ['Night trains: a short history', 'https://citylibrary.example/night-trains', 4400],
];

let visits = PAGES.map(([title, url, minutesAgo]): PageVisit => {
  return { title, url, icon: null, at: Date.now() - minutesAgo * MINUTE };
});

/** Only the places that this stand-in can show. */
export function settingsUrl(place: SettingsPlace): string {
  return `meow://settings/${place === 'clearBrowsingData' ? '#privacy/clear' : ''}`;
}

/** What the core answers to commands about the history and browsing data. */
export function answerHistory(command: UiCommand): UiEvent[] {
  if (command.type === 'history') {
    const { command: order } = command;
    if (order.type === 'find') return [{ type: 'historyFound', list: find(order) }];
    if (order.type !== 'remove') return [];
    visits = visits.filter(({ url }) => url !== order.url);
    return [{ type: 'historyChanged' }];
  }
  if (command.type !== 'browsingData') return [];
  const { command: order } = command;
  switch (order.type) {
    case 'countPages':
      return [{ type: 'visitedPagesCounted', span: order.span, count: visits.length }];
    case 'measureCache':
      return [{ type: 'cacheMeasured', sizeBytes: 212_000_000 }];
    case 'clear':
      if (order.data.history) visits = [];
      return [{ type: 'browsingDataCleared', isComplete: true }, { type: 'historyChanged' }];
  }
}

function find({ number, text }: { number: number; text: string }): HistoryList {
  const words = text.toLowerCase().split(/\s+/);
  const found = visits.filter(({ title, url }) => {
    const all = `${title} ${url}`.toLowerCase();
    return words.every((word) => all.includes(word));
  });
  const closed = text ? [] : visits.slice(0, 2).map((page, id) => ({ id, page }));
  return { number, visits: found, closed, icons: [], next: null };
}
