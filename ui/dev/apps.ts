/**
 * Plays installed websites. `?installable` offers the first page, `?apps=3` are installed, and `?app` shows the
 * window of one.
 */
import type { AppCommand, AppOffer, InstalledApp, UiCommand, UiEvent } from '../src/protocol.ts';
import { letterIcon } from './sample.ts';

const APPS: InstalledApp[] = [
  {
    id: '1',
    name: 'Railguide',
    website: { before: 'www.', domain: 'railguide.example' },
    icon: letterIcon('R', 205),
  },
  {
    id: '2',
    name: 'Mail',
    website: { before: '', domain: 'mail.example' },
    icon: letterIcon('M', 217),
  },
  { id: '3', name: 'Tour planner', website: { before: '', domain: 'tours.example' }, icon: null },
];
const [OFFER] = APPS;
let installed: InstalledApp[] | null = null;

export function createApp(options: URLSearchParams): InstalledApp | null {
  return options.has('app') ? (OFFER ?? null) : null;
}

export function answerApps(
  command: UiCommand,
  options: URLSearchParams,
  broadcast: (event: UiEvent) => void,
): void {
  if (command.type !== 'apps') return;
  installed ??= APPS.slice(0, Number(options.get('apps') ?? '3'));
  if (command.command.type === 'describeOffer') {
    if (OFFER) broadcast({ type: 'appOffered', offer: OFFER satisfies AppOffer });
    return;
  }
  installed = change(installed, command.command);
  broadcast({ type: 'apps', apps: installed });
}

function change(apps: InstalledApp[], command: AppCommand): InstalledApp[] {
  if (command.type === 'remove') return apps.filter(({ id }) => id !== command.id);
  return apps;
}
