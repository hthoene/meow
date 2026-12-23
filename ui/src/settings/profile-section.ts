import { connectSelect } from '@slop2gether/theme/components/select.mjs';

import { byId, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import { createLock, createMark, profileName } from '../profiles/mark.ts';
import type {
  FirstProfile,
  PasswordAction,
  PasswordProblem,
  ProfileButton,
  ProfileEntry,
  ProfileId,
  ProfileOptions,
  Profiles,
} from '../protocol.ts';
import { Choice } from './choice.ts';
import { PasswordDialog } from './password-dialog.ts';
import { ProfileDialog } from './profile-dialog.ts';
import { createDescription, Question } from './question.ts';
import { createBox, createRow, createSegments } from './row.ts';

/** The address that opens the form for a new profile. */
const NEW_PROFILE = '#profiles/new';
const PROFILES = '#profiles';

/** The list of profiles, what the user can do with them, and which one opens at the start. */
export class ProfileSection {
  readonly #send: SendCommand;
  readonly #list = byId('profile-list', HTMLElement);
  readonly #create = byId('new-profile', HTMLButtonElement);
  readonly #question = new Question({ name: 'delete-profile', accept: 'destructive' });
  readonly #dialog = new ProfileDialog();
  readonly #password: PasswordDialog;
  readonly #status = byId('password-status', HTMLElement);
  readonly #fixed = document.createElement('select');
  readonly #picker: ReturnType<typeof connectSelect>;
  readonly #firstRow: HTMLElement;
  readonly #fixedRow: HTMLElement;
  readonly #first: Choice<FirstProfile['type']>;
  readonly #button: Choice<ProfileButton>;
  #profiles: Profiles | null = null;

  constructor(send: SendCommand) {
    this.#send = send;
    this.#password = new PasswordDialog(send);
    this.#fixed.className = 's2g-select';
    this.#firstRow = createRow(
      'firstProfile',
      createSegments('first-profile', { last: 'lastUsed', fixed: 'alwaysSame', ask: 'ask' }),
    );
    this.#fixedRow = createRow('fixedProfile', this.#fixed);
    byId('profile-options', HTMLElement).append(
      this.#firstRow,
      this.#fixedRow,
      createRow(
        'profileButton',
        createSegments('profile-button', {
          automatic: 'automatic',
          always: 'always',
          never: 'never',
        }),
      ),
    );
    this.#picker = connectSelect(this.#fixed);
    this.#first = new Choice<FirstProfile['type']>('first-profile', (type) => {
      this.#chooseFirst(type);
    });
    this.#button = new Choice<ProfileButton>('profile-button', (button) => {
      this.#change({ button });
    });
    this.#fixed.addEventListener('change', () => {
      this.#change({ first: { type: 'fixed', id: Number(this.#fixed.value) } });
    });
    this.#listen();
  }

  show(profiles: Profiles): void {
    const isFirst = this.#profiles === null;
    const focused = document.activeElement?.getAttribute('data-action');
    this.#profiles = profiles;
    const { all, current, options } = profiles;
    this.#list.replaceChildren(
      ...all.map((profile) => this.#createProfile(profile, profile.id === current, all.length > 1)),
      this.#createPrivateWindow(),
    );
    if (focused) this.#restoreFocus(focused);
    byId('no-passwords', HTMLElement).hidden = profiles.canProtect;
    this.#fixed.replaceChildren(
      ...all.map((profile) => new Option(profileName(profile), String(profile.id))),
    );
    const { first, button } = options;
    this.#fixed.value = String(first.type === 'fixed' ? first.id : (current ?? all[0]?.id));
    this.#picker.update();
    this.#first.show(first.type);
    this.#button.show(button);
    // The question is pointless with a single profile.
    this.#firstRow.hidden = all.length < 2;
    this.#fixedRow.hidden = all.length < 2 || first.type !== 'fixed';
    if (isFirst) this.#openRequested();
  }

  /** Writes the texts again after the language changed. */
  translate(): void {
    if (this.#profiles) this.show(this.#profiles);
  }

  receiveAnswer(action: PasswordAction, problem: PasswordProblem | null): void {
    const dialog = action === 'create' ? this.#dialog : this.#password;
    const wasOpen = dialog.isOpen;
    dialog.receiveAnswer(problem);
    if (action === 'change' && problem === null) setText(this.#status, texts().passwordChanged);
    // The user did not wait for the answer.
    if (!wasOpen && problem !== null) setText(this.#status, describeProblem(problem));
  }

  #listen(): void {
    this.#create.dataset['action'] = 'create';
    this.#create.addEventListener('click', () => {
      this.#openNew();
    });
    addEventListener('hashchange', () => {
      this.#openRequested();
    });
  }

  /** The menu in the toolbar leads here. */
  #openRequested(): void {
    if (location.hash !== NEW_PROFILE || !this.#profiles) return;
    history.replaceState(null, '', PROFILES);
    this.#openNew();
  }

  #openNew(): void {
    const newest = Math.max(0, ...(this.#profiles?.all ?? []).map(({ id }) => id));
    this.#status.textContent = '';
    this.#dialog.create(newest + 1, this.#profiles?.canProtect ?? false, (look, password) => {
      this.#send({ type: 'createProfile', look, password });
    });
  }

  #chooseFirst(type: FirstProfile['type']): void {
    this.#change({ first: type === 'fixed' ? { type, id: Number(this.#fixed.value) } : { type } });
  }

  #change(options: Partial<ProfileOptions>): void {
    if (!this.#profiles) return;
    const changed = { ...this.#profiles.options, ...options };
    this.#send({ type: 'setProfileOptions', options: changed });
  }

  #askToDelete(id: number, name: string): void {
    const { deleteQuestion, deleteLoss, deleteWarning, deleteForever } = texts();
    this.#question.ask({
      title: deleteQuestion(name),
      content: [createDescription(deleteLoss), createDescription(deleteWarning)],
      accept: deleteForever,
      onAccept: () => {
        this.#send({ type: 'deleteProfile', id });
      },
    });
  }

  #createProfile(profile: ProfileEntry, isCurrent: boolean, isDeletable: boolean): HTMLElement {
    const name = profileName(profile);
    const actions = [
      this.#createAction('edit', profile, texts().edit, texts().editProfile(name), () => {
        this.#dialog.edit(profile, name, (look) => {
          this.#send({ type: 'changeProfile', id: profile.id, look });
        });
      }),
    ];
    if (!isCurrent) {
      actions.unshift(
        this.#createAction('open', profile, texts().open, texts().openProfile(name), () => {
          this.#send({ type: 'switchProfile', id: profile.id });
        }),
      );
    }
    if (this.#profiles?.canProtect) {
      actions.push(
        this.#createAction('password', profile, texts().password, texts().passwordOf(name), () => {
          this.#openPassword(profile.id, name);
        }),
      );
    }
    if (isDeletable) {
      actions.push(
        this.#createAction('delete', profile, texts().delete, texts().deleteProfile(name), () => {
          this.#askToDelete(profile.id, name);
        }),
      );
    }
    return createProfileRow(
      createMark(profile),
      this.#isProtected(profile.id) ? [name, createLock()] : [name],
      isCurrent ? texts().thisWindow : '',
      actions,
      this.#profiles?.exposed.includes(profile.id) ? [createRemains()] : [],
    );
  }

  #openPassword(id: ProfileId, name: string): void {
    this.#status.textContent = '';
    if (this.#isProtected(id)) this.#password.change(id, name);
    else this.#password.protect(id, name, this.#profiles?.needsRestart === id);
  }

  #isProtected(id: ProfileId): boolean {
    return this.#profiles?.protected.includes(id) ?? false;
  }

  #createPrivateWindow(): HTMLElement {
    const { privateWindow, privateHint, openPrivateWindow } = texts();
    const open = createButton('private', openPrivateWindow, () => {
      this.#send({ type: 'openPrivateWindow' });
    });
    return createProfileRow(createMark(null), [privateWindow], privateHint, [open]);
  }

  #createAction(
    kind: string,
    { id }: ProfileEntry,
    text: string,
    name: string,
    action: () => void,
  ): HTMLButtonElement {
    const button = createButton(`${kind} ${String(id)}`, text, action);
    button.ariaLabel = name;
    return button;
  }

  /** The button that had the focus was built again, or is gone together with its profile. */
  #restoreFocus(action: string): void {
    const button = document.querySelector<HTMLElement>(`[data-action="${action}"]`);
    (button ?? this.#create).focus();
  }
}

function createProfileRow(
  mark: HTMLElement,
  name: (string | HTMLElement)[],
  explanation: string,
  actions: HTMLElement[],
  remarks: HTMLElement[] = [],
): HTMLElement {
  const title = createBox('meow-row-label meow-profile-title');
  const hint = createBox('s2g-form-field-hint');
  title.append(...name);
  hint.textContent = explanation;
  const row = createBox(
    's2g-setting-row meow-profile-row',
    mark,
    createBox('s2g-setting-row-text', title, hint, ...remarks),
    createBox('s2g-setting-row-control meow-profile-actions', ...actions),
  );
  row.role = 'listitem';
  return row;
}

/** Says beneath the name that readable files of the profile are left. */
function createRemains(): HTMLElement {
  const { title, advice } = texts().readableRest;
  const label = document.createElement('strong');
  const remains = createBox('s2g-form-field-hint meow-profile-remains');
  label.textContent = `${title}.`;
  remains.append(label, ` ${advice}`);
  return remains;
}

/** `action` finds the button again after the list was built anew. */
function createButton(action: string, text: string, run: () => void): HTMLButtonElement {
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 's2g-button';
  button.textContent = text;
  button.dataset['action'] = action;
  button.addEventListener('click', run);
  return button;
}

function describeProblem(problem: PasswordProblem): string {
  if (problem === 'wrong') return texts().wrongPassword;
  const { title, advice } = texts().passwordProblems[problem];
  return `${title}. ${advice}`;
}
