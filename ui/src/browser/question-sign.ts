import { byId, setIcon, setLabel, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import type { BrowserState, QuestionId, Rect, UiEvent } from '../protocol.ts';
import { describeQuestion, iconOfTopic, isDialog } from '../question.ts';
import { anchorOf } from './anchor.ts';
import { activeTab } from './state.ts';

/**
 * Tells in front of the address that the page asks something. The question itself is in a card, which opens
 * by itself once for each question and again when the user returns to its tab.
 */
export class QuestionSign {
  readonly #button = byId('question', HTMLButtonElement);
  readonly #icon = byId('question-icon', SVGSVGElement);
  readonly #form = byId('address-form', HTMLFormElement);
  readonly #status = byId('question-status', HTMLElement);
  readonly #send: SendCommand;
  #question: QuestionId | null = null;
  /** The question whose card opened, and where. */
  #opened: QuestionId | null = null;
  #place = '';
  #isOpen = false;

  constructor(send: SendCommand) {
    this.#send = send;
    this.#button.addEventListener('click', () => {
      this.#open(true);
    });
    const follow = (): void => {
      if (this.#isOpen && this.#place !== this.#describePlace()) this.#open(false);
    };
    new ResizeObserver(follow).observe(this.#form);
    window.addEventListener('resize', follow);
  }

  render(state: BrowserState, event: UiEvent): void {
    if (event.type === 'menuShown') {
      this.#isOpen = event.menu?.type === 'question';
      this.#button.toggleAttribute('data-open', this.#isOpen);
    }
    const question = activeTab(state)?.question ?? null;
    this.#question = question?.id ?? null;
    this.#button.hidden = question === null;
    const description = question ? describeQuestion(question) : '';
    setText(this.#status, description);
    if (!question) {
      this.#opened = null;
      return;
    }
    setIcon(this.#icon, iconOfTopic(question.topic));
    setLabel(this.#button, description);
    // It must not take the user out of another program.
    if (this.#opened !== question.id && state.window.focused)
      this.#open(isDialog(question.topic) && !isTyping());
  }

  #open(focus: boolean): void {
    if (this.#question === null) return;
    this.#opened = this.#question;
    this.#place = this.#describePlace();
    this.#send({ type: 'showQuestion', id: this.#question, place: this.#area(), focus });
  }

  #area(): Rect {
    return anchorOf(this.#form).button;
  }

  #describePlace(): string {
    return Object.values(this.#area()).join();
  }
}

/** Whether the keys belong to the interface, for example to the address bar. */
function isTyping(): boolean {
  return document.hasFocus() && document.activeElement instanceof HTMLInputElement;
}
