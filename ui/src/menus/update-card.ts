import { applyAppearance } from '../appearance.ts';
import { byId, setText } from '../dom.ts';
import { connectHost } from '../host.ts';
import { applyLanguage } from '../language.ts';
import type { Updates } from '../protocol.ts';
import { describeOffer, nextStep, waitingVersion } from '../update-status.ts';

const card = byId('card', HTMLElement);
const button = byId('step', HTMLButtonElement);
let next: ReturnType<typeof nextStep> = null;

const send = connectHost((event) => {
  if (event.type === 'snapshot') {
    applyAppearance(event.state.appearance);
    applyLanguage(event.state.appearance.language);
    show(event.state.updates);
  } else if (event.type === 'updatesChanged') show(event.updates);
});
button.addEventListener('click', () => {
  // The browser closes the card with the command.
  if (next) send({ type: next });
});
send({ type: 'ready' });

function show(updates: Updates): void {
  const version = waitingVersion(updates);
  // Meow looks for updates while the card is open too. The offer stays until there is another one.
  if (version === null) return;
  next = nextStep(updates.status);
  const { title, hint, step } = describeOffer(updates, version);
  setText(byId('title', HTMLElement), title);
  setText(byId('hint', HTMLElement), hint);
  setText(button, step);
  card.hidden = false;
  button.focus({ focusVisible: false });
}
