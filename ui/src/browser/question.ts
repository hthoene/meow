interface QuestionParts {
  icon: Element;
  /** Who asks, followed by what it is about. */
  title: [who: string, what: string];
  details: string;
  hasFailed?: boolean;
  actions: HTMLButtonElement[];
}

/** Creates a question that appears below the toolbar. */
export function createQuestion({
  icon,
  title: [who, what],
  details,
  hasFailed = false,
  actions,
}: QuestionParts): HTMLElement {
  const title = document.createElement('p');
  const strong = document.createElement('strong');
  strong.textContent = who;
  title.append(strong, ` ${what}`);
  const description = document.createElement('p');
  description.className = hasFailed ? 'meow-question-error' : 'meow-question-details';
  description.textContent = details;
  const text = document.createElement('div');
  text.className = 'meow-question-text';
  text.append(title, description);

  const buttons = document.createElement('div');
  buttons.className = 'meow-question-actions';
  buttons.append(...actions);

  const element = document.createElement('div');
  element.className = 'meow-question';
  element.append(icon, text, buttons);
  return element;
}

interface Action {
  id: string;
  text: string;
  /** Says more than the text, for assistive technology. */
  label?: string;
  variant?: 'primary' | 'secondary';
  onClick: () => void;
}

export function createAction({
  id,
  text,
  label,
  variant = 'secondary',
  onClick,
}: Action): HTMLButtonElement {
  const button = document.createElement('button');
  button.type = 'button';
  button.id = id;
  button.className = 's2g-button';
  button.dataset['variant'] = variant;
  button.textContent = text;
  if (label) button.setAttribute('aria-label', label);
  button.addEventListener('click', onClick);
  return button;
}

/** Replaces the questions in a list, and hides it if there are none. */
export function showQuestions(list: HTMLElement, questions: HTMLElement[]): void {
  const focused = document.activeElement?.id;
  list.hidden = questions.length === 0;
  list.replaceChildren(...questions);
  if (focused) document.getElementById(focused)?.focus();
}
