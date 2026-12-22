import { texts } from '../language.ts';
import type { PasswordProblem } from '../protocol.ts';
import { createNotice } from './notice.ts';

/** Says what went wrong and what helps. A wrong password belongs to its field instead. */
export function createProblem(problem: Exclude<PasswordProblem, 'wrong'>): HTMLElement {
  const { title, advice } = texts().passwordProblems[problem];
  return createNotice('error', title, advice);
}
