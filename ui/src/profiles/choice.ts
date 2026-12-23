/**
 * The small window: which profile to use or delete, its password, the progress while it is encrypted,
 * and what is wrong with it.
 */
import { applyAppearance } from '../appearance.ts';
import { byId, setLabel } from '../dom.ts';
import { connectHost } from '../host.ts';
import { applyLanguage, texts } from '../language.ts';
import type { ProfileChoice, ProfileEntry, ProfileId, UiEvent } from '../protocol.ts';
import { ConversionStep } from './conversion-step.ts';
import { DeleteStep } from './delete-step.ts';
import { createDrawing, createLock, createMark, profileName } from './mark.ts';
import { PasswordStep } from './password-step.ts';
import { RecoveryStep } from './recovery-step.ts';
import { TRASH } from './symbols.ts';

const CROSS = 'm7 7 10 10M17 7 7 17';

const page = byId('choice', HTMLElement);
const choose = byId('choose', HTMLElement);
const list = byId('profiles', HTMLElement);
const close = byId('close', HTMLButtonElement);
const send = connectHost(receive);
const password = new PasswordStep(send);
const conversion = new ConversionStep(send);
const recovery = new RecoveryStep(send);
const deletion = new DeleteStep(send, () => {
  askToDelete(null);
});
let current: ProfileChoice | null = null;
/** The user has to confirm this one. */
let deleted: ProfileId | null = null;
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
  current = choice;
  applyAppearance(appearance);
  applyLanguage(appearance.language);
  const isFirst = page.hidden;
  page.hidden = false;
  // The browser keeps the window open while it works on the files.
  close.hidden = step.type === 'convert';
  document.title = showStep(choice);
  // The window appears once the page is drawn.
  if (isFirst) send({ type: 'resized', height: 0, left: 0, right: 0 });
}

/** Returns the title of the window. */
function showStep(choice: ProfileChoice): string {
  const { step, profiles } = choice;
  const isExposed = step.type !== 'choose' && choice.exposed.includes(step.profile);
  password.show(step.type === 'password' ? step : null, profiles, isExposed);
  recovery.show(step.type === 'displaced' ? step : null, profiles);
  const isConversion = step.type === 'convert' || step.type === 'failed' || step.type === 'exposed';
  conversion.show(isConversion ? step : null, profiles, isExposed);
  if (step.type !== 'choose') deleted = null;
  const doomed = profiles.find(({ id }) => id === deleted) ?? null;
  const question = deletion.show(doomed);
  choose.hidden = step.type !== 'choose' || doomed !== null;
  if (step.type !== 'choose') {
    const profile = profiles.find(({ id }) => id === step.profile);
    return profile ? profileName(profile) : '';
  }
  if (doomed) return question;
  showList(choice);
  return texts().chooseProfile;
}

/** Shows the list again without a profile. */
function askToDelete(profile: ProfileId | null): void {
  deleted = profile;
  if (current) show(current);
}

function showList({ profiles, protected: locked, suggested }: ProfileChoice): void {
  const buttons = profiles.map((profile) => createProfile(profile, locked.includes(profile.id)));
  list.replaceChildren(
    ...profiles.map((profile, position) => {
      const item = document.createElement('li');
      item.append(buttons[position] ?? '');
      // The others can be opened, and deleted in the settings.
      if (locked.includes(profile.id)) item.append(createDelete(profile));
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

function createDelete(profile: ProfileEntry): HTMLButtonElement {
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 's2g-button s2g-icon-button meow-choice-delete';
  setLabel(button, texts().deleteProfile(profileName(profile)));
  button.append(createDrawing(TRASH));
  button.addEventListener('click', () => {
    askToDelete(profile.id);
  });
  return button;
}
