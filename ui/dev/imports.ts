/** Plays other browsers: none with `?others=none`, and one whose files are damaged with `?others=damaged`. */
import type { ImportCommand, ImportResult, OtherProfile, UiEvent } from '../src/protocol.ts';

const PROFILES: OtherProfile[] = [
  { id: 0, browser: 'chrome', name: 'Home' },
  { id: 1, browser: 'chrome', name: 'Work' },
  { id: 2, browser: 'edge', name: 'Profile 1' },
  { id: 3, browser: 'firefox', name: 'default-release' },
];

export function answerImport(
  command: ImportCommand,
  options: URLSearchParams,
  broadcast: (event: UiEvent) => void,
): void {
  const others = options.get('others');
  switch (command.type) {
    case 'findBrowsers':
      broadcast({ type: 'passwordFileChosen', name: null });
      broadcast({ type: 'otherProfilesFound', profiles: others === 'none' ? [] : PROFILES });
      return;
    case 'choosePasswordFile':
      broadcast({ type: 'passwordFileChosen', name: 'Chrome Passwords.csv' });
      return;
    case 'start': {
      const result = others === 'damaged' ? failures() : successes();
      const { bookmarks, history, passwords } = command;
      setTimeout(
        () => {
          broadcast({
            type: 'importFinished',
            result: {
              bookmarks: bookmarks ? result.bookmarks : null,
              history: history ? result.history : null,
              passwords: passwords ? result.passwords : null,
            },
          });
        },
        Number(options.get('load') ?? '1500'),
      );
    }
  }
}

function successes(): ImportResult {
  return {
    bookmarks: { type: 'done', added: 128, kept: 3, leftOut: 2 },
    history: { type: 'done', added: 4210, kept: 0, leftOut: 0 },
    passwords: { type: 'done', added: 86, kept: 1, leftOut: 0 },
  };
}

function failures(): ImportResult {
  return {
    bookmarks: { type: 'failed', problem: 'damaged' },
    history: { type: 'failed', problem: 'unreadable' },
    passwords: { type: 'failed', problem: 'damaged' },
  };
}
