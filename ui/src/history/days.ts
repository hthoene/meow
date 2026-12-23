import type { HistoryList, PageVisit } from '../protocol.ts';

/** All visits of a day, the last one first. */
export interface Day {
  /** Its first moment, in milliseconds since 1970. */
  start: number;
  /** The first moment of the next one. */
  end: number;
  /** Only the last visit of each page. */
  visits: PageVisit[];
}

/** Arranges visits, the last one first, by the days on which they were. */
export function groupByDay(visits: PageVisit[]): Day[] {
  const days: Day[] = [];
  let pages = new Set<string>();
  for (const visit of visits) {
    let day = days.at(-1);
    if (!day || visit.at < day.start) {
      day = { start: startOfDay(visit.at, 0), end: startOfDay(visit.at, 1), visits: [] };
      days.push(day);
      pages = new Set();
    }
    if (pages.has(visit.url)) continue;
    pages.add(visit.url);
    day.visits.push(visit);
  }
  return days;
}

/** Some days have 23 or 25 hours. */
export function startOfDay(time: number, daysLater: number): number {
  const date = new Date(time);
  return new Date(date.getFullYear(), date.getMonth(), date.getDate() + daysLater).getTime();
}

/** Adds the next part of a list. The icons of the parts are numbered separately. */
export function appendList(list: HistoryList, next: HistoryList): HistoryList {
  const offset = list.icons.length;
  const visits = next.visits.map((visit) => ({
    ...visit,
    icon: visit.icon === null ? null : visit.icon + offset,
  }));
  return {
    ...list,
    visits: [...list.visits, ...visits],
    icons: [...list.icons, ...next.icons],
    next: next.next,
  };
}
