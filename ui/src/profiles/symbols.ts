import type { ProfileSymbol } from '../protocol.ts';

/** The drawing of each symbol, as lines on a square of 24 units. */
export const SYMBOLS = {
  briefcase: 'M4 8h16v11H4zM9 8V5h6v3M4 13h16',
  house: 'm4 11 8-7 8 7M6 9.5V19h12V9.5',
  book: 'M12 7C10 5.5 7.5 5 4 5v13c3.5 0 6 .5 8 2 2-1.5 4.5-2 8-2V5c-3.5 0-6 .5-8 2zv13',
  bag: 'M5.5 8h13l1 12h-15zM9 10.5V7a3 3 0 0 1 6 0v3.5',
  gamepad:
    'M7.5 7.5h9A4.5 4.5 0 0 1 21 12v2.5a2.7 2.7 0 0 1-5 1.5l-.8-1H8.8l-.8 1a2.7 2.7 0 0 1-5-1.5V12a4.5 4.5 0 0 1 4.5-4.5zM8 10v3m-1.5-1.5h3m6.5 0v.1',
  heart:
    'M12 19.5C6 15.5 3.5 12.5 3.5 9.2A4.3 4.3 0 0 1 12 7.6a4.3 4.3 0 0 1 8.5 1.6c0 3.3-2.5 6.3-8.5 10.3z',
  star: 'm12 4 2.5 5.2 5.7.8-4.1 4 1 5.7-5.1-2.7-5.1 2.7 1-5.7-4.1-4 5.7-.8z',
  cat: 'M5 4.5V13a7 7 0 0 0 14 0V4.5L15 8a9 9 0 0 0-6 0zM9.5 12v.6m5-.6v.6M12 15.5v.1',
} as const satisfies Record<ProfileSymbol, string>;

/** Stands for a guest, who has no profile. */
export const PERSON =
  'M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4.5 20c.5-3.5 3.5-5.5 7.5-5.5s7 2 7.5 5.5';

/** Marks a profile with a password. */
export const LOCK = 'M5.5 11h13v9h-13zM8.5 11V7.5a3.5 3.5 0 0 1 7 0V11';

export const EYE =
  'M2.5 12c2.2-4.2 5.5-6.3 9.5-6.3s7.3 2.1 9.5 6.3c-2.2 4.2-5.5 6.3-9.5 6.3s-7.3-2.1-9.5-6.3zM12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z';
export const EYE_CROSSED = `${EYE}M4.5 4.5l15 15`;

export const TRASH = 'M4.5 7h15M9.5 7V4.5h5V7M6.5 7l.8 12.5h9.4L17.5 7M10.2 10.5v5.5M13.8 10.5v5.5';

export const PLUS = 'M12 5v14M5 12h14';

export const SYMBOL_NAMES = Object.keys(SYMBOLS) as ProfileSymbol[];
