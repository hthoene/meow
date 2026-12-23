/** Plays the updates of Meow. */
import type { BrowserState, UiCommand, UiEvent, Updates } from '../src/protocol.ts';

/** `loadTime` is how long every step takes, in milliseconds. */
export function answerUpdates(
  command: UiCommand,
  state: BrowserState,
  loadTime: number,
  broadcast: (event: UiEvent) => void,
): void {
  const change = (change: Partial<Updates>): void => {
    state.updates = { ...state.updates, ...change };
    broadcast({ type: 'updatesChanged', updates: state.updates });
  };
  const changeSoon = (soon: Partial<Updates>): void => {
    setTimeout(() => {
      change(soon);
    }, loadTime);
  };
  switch (command.type) {
    case 'setUpdateSettings':
      change({ settings: command.settings });
      return;
    case 'checkForUpdate':
      change({ status: { type: 'checking' } });
      changeSoon({ status: { type: 'upToDate' } });
      return;
    case 'installUpdate':
      change({ status: { type: 'downloading', version: '0.2.0' } });
      changeSoon({ status: { type: 'ready', version: '0.2.0' } });
      return;
  }
}
