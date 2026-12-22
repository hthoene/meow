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
