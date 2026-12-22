/** The small window: which profile to use, its password, and the progress while it is encrypted. */
import { applyAppearance } from '../appearance.ts';
import { byId } from '../dom.ts';
import { connectHost } from '../host.ts';
import { applyLanguage, texts } from '../language.ts';
import type { ProfileChoice, ProfileEntry, UiEvent } from '../protocol.ts';
import { ConversionStep } from './conversion-step.ts';
import { createDrawing, createLock, createMark, profileName } from './mark.ts';
import { PasswordStep } from './password-step.ts';

const CROSS = 'm7 7 10 10M17 7 7 17';

const page = byId('choice', HTMLElement);
const choose = byId('choose', HTMLElement);
const list = byId('profiles', HTMLElement);
const close = byId('close', HTMLButtonElement);
const send = connectHost(receive);
const password = new PasswordStep(send);
const conversion = new ConversionStep(send);
close.append(createDrawing(CROSS));
close.addEventListener('click', () => {
  send({ type: 'closeWindow' });
});
send({ type: 'ready' });

function receive(event: UiEvent): void {
  if (event.type !== 'profileChoice') return;
  show(event.choice);
}

function show(choice: ProfileChoice): void {
  const { appearance, step } = choice;
  applyAppearance(appearance);
  applyLanguage(appearance.language);
  const isFirst = page.hidden;
  page.hidden = false;
  // The browser keeps the window open while it works on the files.
  close.hidden = step.type === 'convert';
  choose.hidden = step.type !== 'choose';
  document.title = showStep(choice);
  // The window appears once the page is drawn.
  if (isFirst) send({ type: 'resized', height: 0, left: 0, right: 0 });
}

/** Returns the title of the window. */
function showStep(choice: ProfileChoice): string {
  const { step, profiles } = choice;
  password.show(step.type === 'password' ? step : null, profiles);
  conversion.show(step.type === 'convert' || step.type === 'failed' ? step : null, profiles);
  if (step.type !== 'choose') {
    const profile = profiles.find(({ id }) => id === step.profile);
    return profile ? profileName(profile) : '';
  }
  showList(choice);
  return texts().chooseProfile;
}

function showList({ profiles, protected: locked, suggested }: ProfileChoice): void {
  const buttons = profiles.map((profile) => createProfile(profile, locked.includes(profile.id)));
  list.replaceChildren(
    ...buttons.map((button) => {
      const item = document.createElement('li');
      item.append(button);
      return item;
    }),
  );
  const position = profiles.findIndex(({ id }) => id === suggested);
  buttons[Math.max(0, position)]?.focus();
}

function createProfile(profile: ProfileEntry, isProtected: boolean): HTMLButtonElement {
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 's2g-button';
  button.append(createMark(profile), profileName(profile));
  if (isProtected) button.append(createLock());
  button.addEventListener('click', () => {
    send({ type: 'switchProfile', id: profile.id });
  });
  return button;
}
