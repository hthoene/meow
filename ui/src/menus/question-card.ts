import { applyAppearance } from '../appearance.ts';
import { activeTab, applyEvent } from '../browser/state.ts';
import { byId, createIcon, setText } from '../dom.ts';
import { connectHost } from '../host.ts';
import { applyLanguage, texts } from '../language.ts';
import type { BrowserState, PageQuestion, QuestionAnswer } from '../protocol.ts';
import { createName, fullName, isDialog, wishesOf } from '../question.ts';
import { Dialog } from './dialog.ts';

const card = byId('card', HTMLElement);
const remember = byId('remember', HTMLInputElement);
let state: BrowserState | null = null;
let shown: PageQuestion | null = null;

const send = connectHost((event) => {
  if (event.type === 'snapshot') state = event.state;
  if (!state) return;
  state = applyEvent(state, event);
  applyAppearance(state.appearance);
  applyLanguage(state.appearance.language);
  // The browser closes the card with its question, and opens another one for the next.
  shown ??= activeTab(state)?.question ?? null;
  if (shown && !dialog.show(shown, activeTab(state))) show(shown);
});
const dialog = new Dialog(answer);
byId('decline', HTMLButtonElement).addEventListener('click', () => {
  decide(false);
});
byId('allow', HTMLButtonElement).addEventListener('click', () => {
  decide(true);
});
send({ type: 'ready' });

function decide(allow: boolean): void {
  if (shown?.topic.type === 'permissions')
    answer({ type: 'permission', allow, remember: remember.checked });
  else answer({ type: allow ? 'accept' : 'decline' });
}

function answer(given: QuestionAnswer): void {
  if (shown) send({ type: 'answerQuestion', id: shown.id, answer: given });
}

function show({ website, around, topic }: PageQuestion): void {
  if (isDialog(topic)) return;
  const all = texts();
  byId('website', HTMLElement).replaceChildren(
    ...createName(website ?? { before: '', domain: all.thisPage }),
  );
  const page = byId('around', HTMLElement);
  page.hidden = around === null;
  setText(page, around ? all.embeddedIn(fullName(around)) : '');
  byId('wishes', HTMLElement).replaceChildren(
    ...wishesOf(topic).map(({ icon, text, details }) => createWish(icon, text, details)),
  );
  const isAboutLink = topic.type === 'program';
  const isImpossible = isAboutLink && topic.program === null;
  byId('note', HTMLElement).hidden = !isImpossible;
  byId('remember-choice', HTMLElement).hidden = isAboutLink || !topic.canRemember;
  const allow = byId('allow', HTMLButtonElement);
  allow.hidden = isImpossible;
  setText(allow, isAboutLink ? all.open : all.allow);
  const decline = isImpossible ? all.close : all.cancel;
  setText(byId('decline', HTMLElement), isAboutLink ? decline : all.block);
  if (!card.hidden) return;
  card.hidden = false;
  // No button has the focus, so that a key meant for the page decides nothing.
  card.focus();
}

function createWish(icon: string, text: string, details?: string): HTMLElement {
  const wish = document.createElement('li');
  const name = document.createElement('span');
  name.textContent = text;
  wish.append(createIcon(icon), name);
  if (details !== undefined) {
    const more = document.createElement('p');
    more.className = 'meow-question-address meow-slim-scrollbar';
    more.dir = 'ltr';
    more.textContent = details;
    wish.append(more);
  }
  return wish;
}
