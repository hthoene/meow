import { byId, createIcon } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { BrowserState, ProgramQuestion as Question, TabId } from '../protocol.ts';
import { createAction, createQuestion, showQuestions } from './question.ts';

/** Asks below the toolbar whether the visible page may open a link with another program. */
export class ProgramQuestion {
  readonly #element = byId('program-question', HTMLElement);
  readonly #send: SendCommand;
  #shown = '';

  constructor(send: SendCommand) {
    this.#send = send;
  }

  render({ tabs, activeTab }: BrowserState): void {
    const tab = tabs.find(({ id }) => id === activeTab);
    const question = tab?.program;
    const shown = question ? JSON.stringify([texts().languageName, tab.id, question]) : '';
    if (shown === this.#shown) return;
    this.#shown = shown;
    showQuestions(this.#element, question ? [this.#createQuestion(tab.id, question)] : []);
  }

  #createQuestion(id: TabId, { website, program, address }: Question): HTMLElement {
    const all = texts();
    const answer = (open: boolean) => () => {
      this.#send({ type: 'answerProgramQuestion', id, open });
    };
    const decline = createAction({
      id: 'program-decline',
      text: program === null ? all.close : all.cancel,
      onClick: answer(false),
    });
    const open = createAction({
      id: 'program-open',
      text: all.open,
      variant: 'primary',
      onClick: answer(true),
    });
    return createQuestion({
      icon: createIcon('external'),
      title: [
        website ?? all.thisPage,
        program === null ? all.opensWithNothing : all.opensWith(program),
      ],
      details: address,
      actions: program === null ? [decline] : [decline, open],
    });
  }
}
