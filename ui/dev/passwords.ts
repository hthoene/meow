import type { Profiles, UiCommand, UiEvent } from '../src/protocol.ts';

interface Result {
  answer: Extract<UiEvent, { type: 'passwordAnswered' }>;
  /** The profiles that have a password afterwards. */
  locked: Profiles['protected'];
}

/** What a command with a password does. Every password is right except `wrong`. */
export function usePassword(
  command: UiCommand,
  { all, protected: locked }: Profiles,
): Result | null {
  const answer = (action: Result['answer']['action'], password: string): Result['answer'] => ({
    type: 'passwordAnswered',
    action,
    problem: password === 'wrong' ? 'wrong' : null,
  });
  switch (command.type) {
    case 'createProfile': {
      const newest = all.at(-1);
      if (command.password === null || !newest) return null;
      return { answer: answer('create', command.password), locked: [...locked, newest.id] };
    }
    case 'protectProfile':
      return { answer: answer('protect', command.password), locked: [...locked, command.id] };
    case 'changePassword':
      return { answer: answer('change', command.current), locked };
    case 'unprotectProfile':
      return {
        answer: answer('unprotect', command.current),
        locked: locked.filter((id) => id !== command.id),
      };
    default:
      return null;
  }
}
