import { setLabel } from '../dom.ts';

/** Creates a button of the toolbar that something else than the browser itself provides. */
export function createToolButton(
  { title, badge }: { title: string; badge: string },
  icon: Element,
): HTMLButtonElement {
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 'meow-tool';
  setLabel(button, badge ? `${title} (${badge})` : title);
  button.append(icon);
  if (badge) {
    const label = document.createElement('span');
    label.className = 'meow-badge';
    label.textContent = badge;
    button.append(label);
  }
  return button;
}
