import { texts } from './language.ts';
import type { Download } from './protocol.ts';

const BYTE_UNITS = ['byte', 'kilobyte', 'megabyte', 'gigabyte', 'terabyte'];
const MINUTE = 60;
const HOUR = 60 * MINUTE;

/** Whether the download still needs Meow, and would be lost without it. */
export function isUnfinished({ state }: Download): boolean {
  return state.type === 'running' || state.type === 'paused' || state.type === 'dangerous';
}

/** The common progress of downloads from 0 to 1, or `null` if nobody knows a size. */
export function progressOf(downloads: Download[]): number | null {
  let received = 0;
  let total = 0;
  for (const { receivedBytes, totalBytes } of downloads) {
    if (totalBytes === null) return null;
    received += receivedBytes;
    total += totalBytes;
  }
  return total > 0 ? received / total : null;
}

/** For example `3.4 MB`, in the language of the page. */
export function formatSize(bytes: number): string {
  let value = bytes;
  let unit = 0;
  // From 999.5 on, the rounded number would have four digits.
  while (value >= 999.5 && unit < BYTE_UNITS.length - 1) {
    value /= 1000;
    unit += 1;
  }
  const digits = unit >= 2 && value < 99.95 ? 1 : 0;
  return format(value, BYTE_UNITS[unit] ?? 'byte', digits);
}

/** For example `2 min`, rounded up. */
export function formatDuration(seconds: number): string {
  if (seconds < MINUTE) return format(Math.max(seconds, 1), 'second', 0);
  if (seconds < HOUR) return format(Math.ceil(seconds / MINUTE), 'minute', 0);
  return format(Math.ceil(seconds / HOUR), 'hour', 0);
}

function format(value: number, unit: string, maximumFractionDigits: number): string {
  const options = { style: 'unit', unit, unitDisplay: 'short', maximumFractionDigits } as const;
  return new Intl.NumberFormat(document.documentElement.lang, options).format(value);
}

/** What the user has to know about a download besides its name. */
export function describeState({ state, receivedBytes, totalBytes, secondsLeft }: Download): string {
  const all = texts();
  const received = formatSize(receivedBytes);
  const size = totalBytes === null ? received : all.ofTotal(received, formatSize(totalBytes));
  switch (state.type) {
    case 'running':
      return secondsLeft === null ? size : `${size} · ${all.timeLeft(formatDuration(secondsLeft))}`;
    case 'paused':
      return `${size} · ${all.downloadStates.paused}`;
    case 'finished':
      return received;
    case 'missing':
    case 'cancelled':
      return all.downloadStates[state.type];
    case 'dangerous':
      return all.downloadDangers[state.danger];
    case 'failed':
      return all.downloadFailures[state.cause];
  }
}
