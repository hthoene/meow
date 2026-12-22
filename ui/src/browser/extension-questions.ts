import { byId, createIcon } from '../dom.ts';
import { describeAccess } from '../extension-access.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { BrowserState, ExternalExtension } from '../protocol.ts';

/** Asks below the toolbar about each extension that another program on the computer added. */
export class ExtensionQuestions {
  readonly #element = byId('extension-questions', HTMLElement);
  readonly #send: SendCommand;
  #shown = '';

  constructor(send: SendCommand) {
    this.#send = send;
  }

  render({ externalExtensions }: BrowserState): void {
    const questions = externalExtensions.filter(
      ({ isQuestion, hasFailed }) => isQuestion || hasFailed,
    );
    const shown = JSON.stringify([texts().languageName, questions]);
    if (shown === this.#shown) return;
    this.#shown = shown;
    const focused = document.activeElement?.id;
    this.#element.hidden = questions.length === 0;
    this.#element.replaceChildren(...questions.map((question) => this.#createQuestion(question)));
    if (focused) document.getElementById(focused)?.focus();
  }

  #createQuestion(extension: ExternalExtension): HTMLElement {
    const { id, name, icon, access, hasFailed } = extension;
    const all = texts();
    const title = document.createElement('p');
    const strong = document.createElement('strong');
    strong.textContent = name;
    title.append(strong, ` ${all.addedByProgram}`);
    const details = document.createElement('p');
    details.className = hasFailed ? 'meow-question-error' : 'meow-question-access';
    details.textContent = hasFailed ? all.extensionFailed : describeAccess(access);
    const text = document.createElement('div');
    text.className = 'meow-question-text';
    text.append(title, details);

    const setEnabled = (enabled: boolean) => () => {
      this.#send({ type: 'setExtensionEnabled', id, enabled });
    };
    const actions = document.createElement('div');
    actions.className = 'meow-question-actions';
    actions.append(
      createButton(`${id}-remove`, all.remove, all.removeExtension(name), () => {
        this.#send({ type: 'removeExtension', id });
      }),
      createButton(`${id}-off`, all.keepOff, all.keepExtensionOff(name), setEnabled(false)),
      createButton(`${id}-on`, all.enable, all.enableExtension(name), setEnabled(true), 'primary'),
    );

    const element = document.createElement('div');
    element.className = 'meow-question';
    element.append(createQuestionIcon(icon), text, actions);
    return element;
  }
}

function createButton(
  id: string,
  text: string,
  label: string,
  onClick: () => void,
  variant = 'secondary',
): HTMLButtonElement {
  const button = document.createElement('button');
  button.type = 'button';
  button.id = id;
  button.className = 's2g-button';
  button.dataset['variant'] = variant;
  button.textContent = text;
  button.setAttribute('aria-label', label);
  button.addEventListener('click', onClick);
  return button;
}

function createQuestionIcon(address: string | null): Element {
  if (address === null) return createIcon('puzzle');
  const image = new Image();
  image.alt = '';
  image.src = address;
  return image;
}
