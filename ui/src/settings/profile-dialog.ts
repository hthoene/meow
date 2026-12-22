import { connectDialog } from '@slop2gether/theme/components/dialog.mjs';

import { byId, setText } from '../dom.ts';
import { texts } from '../language.ts';
import { createDrawing, createMark, profileLetter, setMarkColor } from '../profiles/mark.ts';
import { PLUS, SYMBOL_NAMES, SYMBOLS } from '../profiles/symbols.ts';
import type { ProfileEntry, ProfileLook } from '../protocol.ts';
import { Choice } from './choice.ts';
import { ColorField } from './color-field.ts';
import { accentPresets } from './palette.ts';

/** The values of the options that are no symbol and no colour. */
const LETTER = 'letter';
const NONE = 'none';
const OWN = 'own';

/** The marks use the same colours in every mode, because their letters adapt to them. */
const PRESETS = accentPresets('dark');
const FIRST_OWN_COLOR = '#ffffff';

type Finish = (look: ProfileLook) => void;

/** The form with the name and the mark of a profile. */
export class ProfileDialog {
  readonly #dialog = byId('profile-dialog', HTMLDialogElement);
  readonly #form = byId('profile-form', HTMLFormElement);
  readonly #title = byId('profile-dialog-title', HTMLElement);
  readonly #name = byId('profile-name', HTMLInputElement);
  readonly #preview = byId('profile-preview', HTMLElement);
  readonly #accept = byId('profile-accept', HTMLButtonElement);
  readonly #symbols = byId('profile-symbols', HTMLElement);
  readonly #colors = byId('profile-colors', HTMLElement);
  readonly #ownColor: ColorField;
  #symbol: Choice<string> | null = null;
  #color: Choice<string> | null = null;
  #letter: HTMLElement | null = null;
  #profile: ProfileEntry = { id: 0, look: { name: '', symbol: null, color: null } };
  #finish: Finish = () => undefined;

  constructor() {
    connectDialog(this.#dialog);
    this.#ownColor = new ColorField({
      name: 'profile-own-color',
      onChange: (color) => {
        this.#change({ color });
      },
    });
    byId('profile-own-color', HTMLElement).append(this.#ownColor.element);
    this.#name.addEventListener('input', () => {
      this.#change({ name: this.#name.value.trim() });
    });
    byId('profile-cancel', HTMLButtonElement).addEventListener('click', () => {
      this.#dialog.requestClose();
    });
    this.#form.addEventListener('submit', (event) => {
      event.preventDefault();
      this.#dialog.close();
      this.#finish(this.#profile.look);
    });
  }

  /** Asks for the look of a new profile, which will probably get this number. */
  create(id: number, finish: Finish): void {
    this.#accept.textContent = texts().create;
    this.#title.textContent = texts().newProfile;
    this.#open({ id, look: { name: '', symbol: null, color: null } }, finish);
  }

  edit(profile: ProfileEntry, name: string, finish: Finish): void {
    this.#accept.textContent = texts().save;
    this.#title.textContent = texts().editProfile(name);
    this.#open(profile, finish);
  }

  #open(profile: ProfileEntry, finish: Finish): void {
    this.#finish = finish;
    this.#profile = profile;
    this.#name.value = profile.look.name;
    this.#name.placeholder = texts().profileNumber(profile.id);
    this.#createOptions();
    this.#show();
    this.#dialog.showModal();
    this.#name.focus();
  }

  /** Builds them each time, because the language may have changed. */
  #createOptions(): void {
    const { symbols, presets, letter, noColor, ownColor, ownColorHint, chooseColor } = texts();
    this.#letter = document.createElement('span');
    this.#symbols.replaceChildren(
      createOption('profile-symbol', LETTER, letter, this.#letter),
      ...SYMBOL_NAMES.map((name) =>
        createOption('profile-symbol', name, symbols[name], createDrawing(SYMBOLS[name])),
      ),
    );
    this.#colors.replaceChildren(
      createOption('profile-color', NONE, noColor, createSwatch(null)),
      ...PRESETS.map(({ name, color }) =>
        createOption('profile-color', color, presets[name], createSwatch(color)),
      ),
      createOption('profile-color', OWN, ownColor, createDrawing(PLUS)),
    );
    this.#symbol = new Choice<string>('profile-symbol', (value) => {
      this.#change({ symbol: SYMBOL_NAMES.find((name) => name === value) ?? null });
    });
    this.#color = new Choice<string>('profile-color', (value) => {
      const isOwn = value === OWN;
      this.#change({ color: isOwn ? FIRST_OWN_COLOR : value === NONE ? null : value });
      if (isOwn) this.#ownColor.show(FIRST_OWN_COLOR, []);
    });
    this.#ownColor.describe({
      label: ownColor,
      description: ownColorHint,
      choose: chooseColor(texts().profileMark),
      picker: ownColor,
    });
    const { symbol, color } = this.#profile.look;
    this.#symbol.show(symbol ?? LETTER);
    const isPreset = color === null || PRESETS.some((preset) => preset.color === color);
    this.#color.show(isPreset ? (color ?? NONE) : OWN);
    if (color !== null) this.#ownColor.show(color, []);
  }

  #change(look: Partial<ProfileLook>): void {
    this.#profile = { ...this.#profile, look: { ...this.#profile.look, ...look } };
    this.#show();
  }

  #show(): void {
    this.#preview.replaceChildren(createMark(this.#profile));
    if (this.#letter) setText(this.#letter, profileLetter(this.#profile));
    const own = this.#colors.querySelector<HTMLInputElement>(`input[value="${OWN}"]`);
    byId('profile-own-color', HTMLElement).hidden = !own?.checked;
  }
}

/** An option of a SegmentedControl that shows a picture and has a name for assistive technology. */
function createOption(
  group: string,
  value: string,
  name: string,
  picture: Element,
): HTMLLabelElement {
  const option = document.createElement('label');
  const input = document.createElement('input');
  input.type = 'radio';
  input.name = group;
  input.value = value;
  input.ariaLabel = name;
  option.title = name;
  option.append(input, picture);
  return option;
}

function createSwatch(color: string | null): HTMLElement {
  const swatch = document.createElement('span');
  swatch.className = 's2g-avatar meow-swatch';
  setMarkColor(swatch, color);
  return swatch;
}
