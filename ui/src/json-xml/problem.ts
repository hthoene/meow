/** Why a document cannot be read. `at` is the place in its text. */

export type Reason =
  | { is: 'empty' | 'moreText' | 'extraComma' | 'openText' | 'control' | 'quotes' }
  | { is: 'noValue' | 'noColon' | 'noComma' | 'badValue' | 'badEscape' | 'openGroup'; name: string }
  | { is: 'noElement' | 'textOutside' | 'secondElement' | 'noName' | 'ampersand' | 'lateStart' }
  | {
      is: 'openPart' | 'openElement' | 'wrongEnd' | 'attribute' | 'twice' | 'entity';
      name: string;
    };

export class Problem extends Error {
  readonly at: number;
  readonly reason: Reason;

  constructor(at: number, reason: Reason) {
    super(reason.is);
    this.at = at;
    this.reason = reason;
  }
}

/** Lets a reader end at the first problem, wherever it finds it. */
export function attempt<T>(read: () => T): T | Problem {
  try {
    return read();
  } catch (error) {
    if (error instanceof Problem) return error;
    throw error;
  }
}
