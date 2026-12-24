/** Plays the system, with the browser for links from `?browser=`. */
import { answerImport } from './imports.ts';
import type { DefaultBrowser, UiCommand, UiEvent } from '../src/protocol.ts';

let browser: DefaultBrowser | null = null;

export function answerSystem(
  command: UiCommand,
  options: URLSearchParams,
  broadcast: (event: UiEvent) => void,
): void {
  if (command.type === 'import') answerImport(command.command, options, broadcast);
  browser ??= (options.get('browser') as DefaultBrowser | null) ?? 'another';
  if (command.type === 'becomeDefaultBrowser' && browser === 'another') browser = 'meow';
  else if (command.type !== 'checkDefaultBrowser') return;
  broadcast({ type: 'defaultBrowserChanged', browser });
}
