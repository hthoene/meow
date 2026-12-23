import { byId, createIcon } from '../dom.ts';
import { describeAccess } from '../extension-access.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { BrowserState, ExternalExtension } from '../protocol.ts';
import { createAction, createQuestion, showQuestions } from './question.ts';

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
    showQuestions(
      this.#element,
      questions.map((question) => this.#createQuestion(question)),
    );
  }

  #createQuestion({ id, name, icon, access, hasFailed }: ExternalExtension): HTMLElement {
    const all = texts();
    const setEnabled = (enabled: boolean) => () => {
      this.#send({ type: 'setExtensionEnabled', id, enabled });
    };
    return createQuestion({
      icon: createQuestionIcon(icon),
      title: [name, all.addedByProgram],
      details: hasFailed ? all.extensionFailed : describeAccess(access),
      hasFailed,
      actions: [
        createAction({
          id: `${id}-remove`,
          text: all.remove,
          label: all.removeExtension(name),
          onClick: () => {
            this.#send({ type: 'removeExtension', id });
          },
        }),
        createAction({
          id: `${id}-off`,
          text: all.keepOff,
          label: all.keepExtensionOff(name),
          onClick: setEnabled(false),
        }),
        createAction({
          id: `${id}-on`,
          text: all.enable,
          label: all.enableExtension(name),
          variant: 'primary',
          onClick: setEnabled(true),
        }),
      ],
    });
  }
}

function createQuestionIcon(address: string | null): Element {
  if (address === null) return createIcon('puzzle');
  const image = new Image();
  image.alt = '';
  image.src = address;
  return image;
}
