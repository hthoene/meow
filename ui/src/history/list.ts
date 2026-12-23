import { byId } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { ClosedPage, HistoryList, PageVisit } from '../protocol.ts';
import { Dates } from './dates.ts';
import { groupByDay, type Day } from './days.ts';
import { createVisit } from './row.ts';

/** More closed tabs appear when the user asks for them. */
const CLOSED_TABS = 5;

/** The closed tabs and visited pages below the search. */
export class VisitList {
  readonly #send: SendCommand;
  readonly #element = byId('visits', HTMLElement);
  #dates = new Dates();
  #list: HistoryList | null = null;
  #words: string[] = [];
  #showsAllClosed = false;

  constructor(send: SendCommand) {
    this.#send = send;
  }

  get isEmpty(): boolean {
    return this.#element.childElementCount === 0;
  }

  show(list: HistoryList, words: string[]): void {
    const focused = this.#focusedRow();
    this.#list = list;
    this.#words = words;
    this.#dates = new Dates();
    this.#element.dataset['hours'] = this.#dates.hasHalves ? '12' : '24';
    this.#element.replaceChildren(
      ...(list.closed.length > 0 ? [this.#createClosed(list.closed)] : []),
      ...groupByDay(list.visits).map((day) => this.#createDay(day)),
    );
    if (focused) this.#focus(focused);
  }

  #createClosed(closed: ClosedPage[]): HTMLElement {
    const shown = this.#showsAllClosed ? closed : closed.slice(0, CLOSED_TABS);
    const rows = shown.map(({ id, page }) =>
      this.#createRow(`closed ${String(id)}`, page, this.#dates.timeOrDay(page.at), {
        open: () => {
          this.#send({ type: 'reopenTab', id });
        },
        remove: () => {
          this.#send({ type: 'history', command: { type: 'forgetClosedTab', id } });
        },
      }),
    );
    const section = createSection('closed', texts().recentlyClosed, rows);
    if (shown.length < closed.length) section.append(this.#createMore(closed.length));
    return section;
  }

  #createMore(count: number): HTMLButtonElement {
    const more = document.createElement('button');
    more.type = 'button';
    more.className = 'meow-visits-more';
    more.textContent = texts().showAllClosed(count);
    more.addEventListener('click', () => {
      this.#showsAllClosed = true;
      if (!this.#list) return;
      this.show(this.#list, this.#words);
      const rows = this.#element.querySelectorAll<HTMLElement>('.meow-visit-page');
      rows[CLOSED_TABS]?.focus();
    });
    return more;
  }

  #createDay({ start, end, visits }: Day): HTMLElement {
    const rows = visits.map((visit) =>
      this.#createRow(`${String(start)} ${visit.url}`, visit, this.#dates.time(visit.at), {
        open: (newTab) => {
          this.#send({ type: 'history', command: { type: 'visit', url: visit.url, newTab } });
        },
        remove: () => {
          const command = { type: 'remove', url: visit.url, since: start, until: end } as const;
          this.#send({ type: 'history', command });
        },
      }),
    );
    return createSection(String(start), this.#dates.day(start), rows);
  }

  #createRow(
    key: string,
    page: PageVisit,
    time: string,
    actions: { open: (inNewTab: boolean) => void; remove: () => void },
  ): HTMLElement {
    const icon = page.icon === null ? null : (this.#list?.icons[page.icon] ?? null);
    return createVisit({ key, page, icon, time, words: this.#words, ...actions });
  }

  /** The row with the focus and those after it, because it may be gone in the next list. */
  #focusedRow(): { keys: string[]; control: string } | null {
    const row = document.activeElement?.closest('.meow-visit');
    if (!row) return null;
    const rows = [...this.#element.querySelectorAll<HTMLElement>('.meow-visit')];
    const position = rows.findIndex((known) => known === row);
    const nearest = [...rows.slice(position), ...rows.slice(0, position).reverse()];
    return {
      keys: nearest.map(({ dataset }) => dataset['key'] ?? ''),
      control: document.activeElement?.className ?? '',
    };
  }

  #focus({ keys, control }: { keys: string[]; control: string }): void {
    const rows = [...this.#element.querySelectorAll<HTMLElement>('.meow-visit')];
    const known = new Map(rows.map((row) => [row.dataset['key'], row]));
    const key = keys.find((wanted) => known.has(wanted));
    known.get(key)?.querySelector<HTMLElement>(`.${control}`)?.focus({ preventScroll: true });
  }
}

function createSection(id: string, title: string, rows: HTMLElement[]): HTMLElement {
  const section = document.createElement('section');
  const heading = document.createElement('h2');
  const list = document.createElement('ul');
  section.className = 'meow-day';
  heading.id = `day-${id}`;
  heading.textContent = title;
  section.setAttribute('aria-labelledby', heading.id);
  list.append(...rows);
  section.append(heading, list);
  return section;
}
