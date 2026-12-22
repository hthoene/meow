import {
  describeWebsites,
  isEmptyAccess,
  listActions,
  NO_ACCESS,
  withoutAccess,
} from '../add-on-access.ts';
import { byId, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { AddOnAccess, AddOnInstallation, AddOnOffer } from '../protocol.ts';
import { Question } from './question.ts';
import { createText } from './row.ts';

/** Installs an add-on from a file, after the user has seen what it may do. */
export class AddOnInstaller {
  readonly #send: SendCommand;
  readonly #choose = byId('choose-add-on', HTMLButtonElement);
  readonly #status = byId('add-on-status', HTMLElement);
  readonly #question: Question;
  /** The file that waits for an answer. */
  #offered = 0;

  constructor(send: SendCommand) {
    this.#send = send;
    this.#question = new Question({
      name: 'install-add-on',
      accept: 'primary',
      isLong: true,
      onCancel: () => {
        send({ type: 'declineAddOn', number: this.#offered });
      },
    });
    this.#choose.addEventListener('click', () => {
      send({ type: 'chooseAddOn' });
    });
  }

  show(installation: AddOnInstallation): void {
    setText(this.#status, describeStatus(installation));
    this.#status.toggleAttribute('data-failed', installation.type === 'failed');
    this.#choose.disabled = ['checking', 'offered', 'installing'].includes(installation.type);
    if (installation.type === 'offered') this.#ask(installation.offer);
    // The question was answered, maybe in another window.
    else this.#question.close();
  }

  #ask(offer: AddOnOffer): void {
    const { number } = offer;
    this.#offered = number;
    this.#question.ask({
      title: createQuestion(offer),
      content: describeOffer(offer),
      accept: texts().acceptAddOn[chooseAnswer(offer)],
      onAccept: () => {
        this.#send({ type: 'acceptAddOn', number });
      },
    });
  }
}

function describeStatus(installation: AddOnInstallation): string {
  const { checkingAddOn, installingAddOn, addOnInstalled, addOnProblems } = texts();
  switch (installation.type) {
    case 'checking':
      return checkingAddOn;
    case 'installing':
      return installingAddOn;
    case 'done':
      return addOnInstalled(installation.name, installation.version);
    case 'failed':
      return addOnProblems[installation.problem];
    default:
      return '';
  }
}

function createQuestion({ name, replaces }: AddOnOffer): string {
  const { installAddOnQuestion, updateAddOnQuestion, replaceAddOnQuestion } = texts();
  if (!replaces) return installAddOnQuestion(name);
  return replaces.order === 'newer' ? updateAddOnQuestion(name) : replaceAddOnQuestion(name);
}

/** The button says what the user agrees to. */
function chooseAnswer({ replaces }: AddOnOffer): keyof ReturnType<typeof texts>['acceptAddOn'] {
  if (!replaces) return 'install';
  const isUpdate = replaces.order === 'newer';
  if (!isEmptyAccess(replaces.added)) return isUpdate ? 'allowAndUpdate' : 'allowAndReplace';
  if (replaces.order === 'older') return 'installOlder';
  return isUpdate ? 'update' : 'replace';
}

function describeOffer({
  version,
  author,
  description,
  access,
  replaces,
}: AddOnOffer): HTMLElement[] {
  const { addOnVersion, addOnAuthor, replacedAddOn } = texts();
  const { addOnMay, addOnMayAlso, addOnMayAlready } = texts();
  const origin = [addOnVersion(version), ...(author ? [addOnAuthor(author)] : [])].join(' · ');
  const elements = [createText('p', 'caption', origin)];
  if (description) elements.push(createText('p', 'body', description));
  if (replaces) {
    const { order, version: installed } = replaces;
    const change = createText('p', 'body', replacedAddOn[order](installed));
    change.classList.toggle('meow-older', order === 'older');
    elements.push(change);
  }
  const added = replaces?.added ?? NO_ACCESS;
  if (isEmptyAccess(added)) return [...elements, createAccess(addOnMay, access)];
  const news = createAccess(addOnMayAlso, added);
  news.dataset['new'] = '';
  elements.push(news);
  const known = withoutAccess(access, added);
  if (!isEmptyAccess(known)) elements.push(createAccess(addOnMayAlready, known));
  return elements;
}

function createAccess(title: string, access: AddOnAccess): HTMLElement {
  const box = document.createElement('div');
  box.className = 'meow-access';
  const actions = listActions(access);
  if (actions.length > 0) {
    const heading = document.createElement('p');
    heading.className = 'meow-access-title';
    heading.textContent = title;
    const list = document.createElement('ul');
    for (const action of actions) {
      const item = document.createElement('li');
      item.textContent = action;
      list.append(item);
    }
    box.append(heading, list);
  }
  const websites = describeWebsites(access) || (actions.length > 0 ? '' : texts().addOnMayNothing);
  if (websites) {
    const line = document.createElement('p');
    line.textContent = websites;
    box.append(line);
  }
  return box;
}
