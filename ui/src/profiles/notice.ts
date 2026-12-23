import { texts } from '../language.ts';

/** The Notice of the theme. */
export function createNotice(
  variant: 'warning' | 'error',
  title: string,
  text: string,
): HTMLElement {
  const notice = document.createElement('div');
  const label = document.createElement('strong');
  const body = document.createElement('div');
  notice.className = 's2g-notice';
  notice.dataset['variant'] = variant;
  notice.role = variant === 'error' ? 'alert' : 'note';
  label.className = 's2g-notice-label';
  label.textContent = title;
  body.className = 's2g-notice-body';
  body.textContent = text;
  notice.append(label, body);
  return notice;
}

/** Says that readable files of a protected profile are left, and what helps. */
export function createRemainsNotice(): HTMLElement {
  const { title, advice } = texts().readableRest;
  return createNotice('warning', title, advice);
}
