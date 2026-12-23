import type { Threat, UiCommand, Warning } from '../src/protocol.ts';

const ID = 1;

/** Reads options such as `?warning=phishing&continue=60&list=`. */
export function createWarning(options: URLSearchParams): Warning | null {
  const threat = options.get('warning');
  if (!threat) return null;
  const minutes = options.get('continue');
  return {
    id: ID,
    site: options.get('site') ?? 'parcel-customs-fee.example',
    threat: threat as Threat,
    source: options.get('list') ?? 'Phishing Army',
    continueMinutes: minutes ? Number(minutes) : null,
  };
}

export function warningUrl(warning: Warning): string {
  return `meow://warning/?${String(warning.id)}`;
}

/** The page of the interface that shows an address of Meow. */
export function pageOf(url: string): string {
  const [, id] = url.split('meow://warning/?');
  if (url.startsWith('meow://history/')) return 'history.html';
  return id ? `warning.html?${id}` : `settings.html${new URL(url).hash}`;
}

export function isAboutWarning(
  command: UiCommand,
): command is Extract<UiCommand, { type: 'describeWarning' | 'leaveWarning' | 'ignoreWarning' }> {
  return /^(describe|leave|ignore)Warning$/.test(command.type);
}
