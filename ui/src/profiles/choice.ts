/** The question at the start which profile to use. */
import { applyAppearance } from '../appearance.ts';
import { byId } from '../dom.ts';
import { connectHost } from '../host.ts';
import { applyLanguage, texts } from '../language.ts';
import type { ProfileChoice, ProfileEntry, UiEvent } from '../protocol.ts';
import { createDrawing, createMark, profileName } from './mark.ts';

const CROSS = 'm7 7 10 10M17 7 7 17';

const page = byId('choice', HTMLElement);
const list = byId('profiles', HTMLElement);
const close = byId('close', HTMLButtonElement);
const send = connectHost(receive);
close.append(createDrawing(CROSS));
close.addEventListener('click', () => {
  send({ type: 'closeWindow' });
});
send({ type: 'ready' });

function receive(event: UiEvent): void {
  if (event.type !== 'profileChoice') return;
  show(event.choice);
}

function show({ profiles, suggested, appearance }: ProfileChoice): void {
  applyAppearance(appearance);
  applyLanguage(appearance.language);
  document.title = texts().chooseProfile;
  const buttons = profiles.map(createProfile);
  list.replaceChildren(
    ...buttons.map((button) => {
      const item = document.createElement('li');
      item.append(button);
      return item;
    }),
  );
  const isFirst = page.hidden;
  page.hidden = false;
  buttons[
    Math.max(
      0,
      profiles.findIndex(({ id }) => id === suggested),
    )
  ]?.focus();
  // The window appears once the page is drawn.
  if (isFirst) send({ type: 'resized', height: 0, left: 0, right: 0 });
}

function createProfile(profile: ProfileEntry): HTMLButtonElement {
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 's2g-button';
  button.append(createMark(profile), profileName(profile));
  button.addEventListener('click', () => {
    send({ type: 'switchProfile', id: profile.id });
  });
  return button;
}
