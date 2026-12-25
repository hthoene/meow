import { byId, setText } from '../dom.ts';
import { texts } from '../language.ts';
import type { PageQuestion, QuestionAnswer, Tab } from '../protocol.ts';
import { createTitle, fullName, isDialog, type DialogTopic } from '../question.ts';
import { SiteIcon } from '../site-icon.ts';

/** Whether agreeing costs something, so that the main button keeps everything as it is. */
function losesInput(
  topic: DialogTopic,
): topic is Extract<DialogTopic, { type: 'leave' | 'switchAccount' }> {
  return topic.type === 'leave' || topic.type === 'switchAccount';
}

/** What a page or a server waits for. Unlike the other questions, the keyboard can answer it at once. */
export class Dialog {
  readonly #form = byId('dialog', HTMLFormElement);
  readonly #title = byId('dialog-title', HTMLElement);
  readonly #around = byId('dialog-around', HTMLElement);
  readonly #text = byId('dialog-text', HTMLElement);
  readonly #hint = byId('dialog-hint', HTMLElement);
  readonly #reply = byId('reply', HTMLInputElement);
  readonly #name = byId('name', HTMLInputElement);
  readonly #password = byId('password', HTMLInputElement);
  readonly #other = byId('dialog-other', HTMLButtonElement);
  readonly #icon = new SiteIcon();
  #topic: DialogTopic | null = null;

  constructor(answer: (answer: QuestionAnswer) => void) {
    byId('dialog-head', HTMLElement).prepend(this.#icon.element);
    this.#form.addEventListener('submit', (event) => {
      event.preventDefault();
      if (this.#topic) answer(this.#mainAnswer(this.#topic));
    });
    this.#other.addEventListener('click', () => {
      answer({ type: this.#topic && losesInput(this.#topic) ? 'accept' : 'decline' });
    });
    this.#form.addEventListener('keydown', (event) => {
      if (event.isComposing || event.repeat) return;
      if (event.key === 'Escape') {
        event.preventDefault();
        answer({ type: 'decline' });
      } else if (event.key === 'Enter' && event.target === this.#form) {
        this.#form.requestSubmit();
      }
    });
  }

  /** Returns whether the question is one of these. */
  show(question: PageQuestion, tab: Tab | undefined): boolean {
    const { topic, website, around } = question;
    if (!isDialog(topic)) return false;
    this.#topic = topic;
    this.#title.replaceChildren(...createTitle({ ...question, topic }));
    this.#around.hidden = around === null;
    setText(this.#around, around ? texts().embeddedIn(fullName(around)) : '');
    const isPage =
      website !== null && !!tab?.website && fullName(website) === fullName(tab.website);
    this.#icon.render(isPage ? tab.icon : null, 'globe');
    this.#showContent(topic);
    if (!this.#form.hidden) return true;
    this.#form.hidden = false;
    this.#focus(topic);
    return true;
  }

  #showContent(topic: DialogTopic): void {
    const all = texts();
    const isMessage = topic.type === 'message';
    const isSignIn = topic.type === 'signIn';
    const text = isMessage ? topic.text : '';
    this.#text.hidden = text === '';
    setText(this.#text, text);
    this.#hint.hidden = !losesInput(topic);
    setText(
      this.#hint,
      topic.type === 'switchAccount' ? all.switchHint(topic.from) : all.leaveHint,
    );
    this.#reply.hidden = !isMessage || topic.reply.type !== 'text';
    byId('name-field', HTMLElement).hidden = !isSignIn;
    byId('password-field', HTMLElement).hidden = !isSignIn;
    this.#other.hidden = isMessage && topic.reply.type === 'nothing';
    const other = {
      message: all.cancel,
      leave: all.leave,
      switchAccount: all.switch,
      signIn: all.cancel,
    };
    setText(this.#other, other[topic.type]);
    const main = {
      message: all.confirm,
      leave: all.stay,
      switchAccount: all.stay,
      signIn: all.signIn,
    };
    setText(byId('dialog-main', HTMLElement), main[topic.type]);
  }

  /** The first field, or no button at all, so that none looks pressed already. */
  #focus(topic: DialogTopic): void {
    if (topic.type === 'signIn') {
      this.#name.focus();
    } else if (topic.type === 'message' && topic.reply.type === 'text') {
      this.#reply.value = topic.reply.suggestion;
      this.#reply.select();
    } else {
      this.#form.focus();
    }
  }

  #mainAnswer(topic: DialogTopic): QuestionAnswer {
    if (topic.type === 'signIn')
      return { type: 'signIn', name: this.#name.value, password: this.#password.value };
    if (losesInput(topic)) return { type: 'decline' };
    return topic.reply.type === 'text'
      ? { type: 'text', text: this.#reply.value }
      : { type: 'accept' };
  }
}
