import { texts } from '../language.ts';
import { startOfDay } from './days.ts';

/** English alone would mean the United States. */
const REGIONS: Record<string, string> = { en: 'en-GB' };

/** Writes times the way the user is used to, in the language of the page. */
export class Dates {
  readonly #time: Intl.DateTimeFormat;
  readonly #day: Intl.DateTimeFormat;
  readonly #shortDay: Intl.DateTimeFormat;
  readonly #today = startOfDay(Date.now(), 0);

  constructor() {
    const language = document.documentElement.lang;
    const system = navigator.language;
    // Some systems name theirs in a way that no formatter understands.
    const isRegion = /^[a-z]+-[A-Z]{2}$/.test(system) && system.startsWith(language);
    const locale = isRegion ? system : (REGIONS[language] ?? language);
    this.#time = new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit' });
    this.#day = new Intl.DateTimeFormat(locale, { weekday: 'long', day: 'numeric', month: 'long' });
    this.#shortDay = new Intl.DateTimeFormat(locale, { day: '2-digit', month: '2-digit' });
  }

  /** Whether times end with AM or PM. */
  get hasHalves(): boolean {
    return this.#time.resolvedOptions().hour12 ?? false;
  }

  time(at: number): string {
    return this.#time.format(at);
  }

  /** The time today, and the day for everything before. */
  timeOrDay(at: number): string {
    return (at < this.#today ? this.#shortDay : this.#time).format(at);
  }

  day(start: number): string {
    if (start === this.#today) return texts().today;
    if (start === startOfDay(this.#today, -1)) return texts().yesterday;
    return this.#day.format(start);
  }
}
