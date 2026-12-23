import type { Texts } from '../languages/en.ts';
import { dateLocale } from '../locale.ts';
import type { CertificateFlaw, PageProblem } from '../protocol.ts';

/** What the page says and offers. */
export interface Look {
  icon: 'warning' | 'offline' | 'page';
  title: string;
  reason: string;
  action: 'leave' | 'tryAgain' | 'loadAgain';
  /** Whether the user may open the website all the same. */
  canContinue?: boolean;
  /** About the consequences. */
  note?: string;
}

export function describe(problem: PageProblem, texts: Texts): Look {
  switch (problem.type) {
    case 'certificate':
      return describeCertificate(problem.flaw, problem.canContinue, texts);
    case 'unencrypted': {
      const note = texts.continueUntilRestart;
      return { ...warn(texts.errors.unencrypted), canContinue: true, note };
    }
    case 'unencryptedForm':
      return { ...warn(texts.errors.unencryptedForm), canContinue: true };
    case 'status':
      return { icon: 'page', ...texts.statusError(problem.status), action: 'tryAgain' };
    case 'crashed':
    case 'ended':
    case 'resend':
      return { icon: 'page', ...texts.errors[problem.type], action: 'loadAgain' };
    case 'blocked':
    case 'noFile':
      return { icon: 'page', ...texts.errors[problem.type], action: 'tryAgain' };
    default:
      return { icon: 'offline', ...texts.errors[problem.type], action: 'tryAgain' };
  }
}

function warn(text: { title: string; reason: string }): Look {
  return { icon: 'warning', ...text, action: 'leave' };
}

function describeCertificate(flaw: CertificateFlaw, canContinue: boolean, texts: Texts): Look {
  const { certificateError } = texts;
  const { title } = certificateError;
  let reason;
  if (flaw.type === 'expired') {
    const date = new Intl.DateTimeFormat(dateLocale(), { dateStyle: 'long' });
    reason = certificateError.expired(date.format(flaw.since));
  } else reason = certificateError[flaw.type];
  const look = { ...warn({ title, reason }), canContinue };
  if (canContinue) return { ...look, note: texts.continueUntilRestart };
  // Another time would solve that one, not another certificate.
  return flaw.type === 'wrongTime' ? look : { ...look, note: texts.noException };
}
