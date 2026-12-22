import {
  applyAppearance,
  COLOR_NAMES,
  COLOR_TOKENS,
  isConfigurable,
  type ColorName,
} from '../appearance.ts';
import { byId } from '../dom.ts';
import { connectHost } from '../host.ts';
import type { Appearance, ColorMode, UiEvent } from '../protocol.ts';
import { COLOR_TEXTS, CONTRAST_WARNING } from '../strings.ts';
import { contrastRatio } from './color.ts';
import { ColorField } from './color-field.ts';
import { accentPresets } from './palette.ts';

const READABLE_CONTRAST = 4.5;

const page = byId('settings', HTMLElement);
const reset = byId('reset', HTMLButtonElement);
const contrast = byId('contrast', HTMLElement);
const modes = document.querySelectorAll<HTMLInputElement>('#modes input');
let appearance: Appearance | null = null;
let sending = false;

const send = connectHost(receive);
const fields = new Map(COLOR_NAMES.map((name) => [name, createField(name)]));
byId('colors', HTMLElement).append(...[...fields.values()].map((field) => field.element));
for (const input of modes) {
  input.addEventListener('change', () => {
    if (appearance) change({ ...appearance, mode: input.value as ColorMode });
    showFields();
  });
}
reset.addEventListener('click', () => {
  if (!appearance) return;
  change({ ...appearance, [appearance.mode]: { accent: null, background: null, text: null } });
  showFields();
});
send({ type: 'ready' });

function receive(event: UiEvent): void {
  const isSnapshot = event.type === 'snapshot';
  if (!isSnapshot && event.type !== 'appearanceChanged') return;
  // While someone edits here, this page is ahead of what the browser reports back.
  if (!isSnapshot && document.hasFocus()) return;
  appearance = isSnapshot ? event.state.appearance : event.appearance;
  showAppearance(appearance);
  showFields();
  page.hidden = false;
}

function createField(name: ColorName): ColorField {
  return new ColorField({
    name,
    ...COLOR_TEXTS[name],
    onChange: (color) => {
      if (!appearance) return;
      const colors = { ...appearance[appearance.mode], [name]: color };
      change({ ...appearance, [appearance.mode]: colors });
    },
  });
}

/** Applies a change here at once and sends at most one message per frame. */
function change(next: Appearance): void {
  appearance = next;
  showAppearance(next);
  if (sending) return;
  sending = true;
  requestAnimationFrame(() => {
    sending = false;
    if (appearance) send({ type: 'setAppearance', appearance });
  });
}

function showAppearance(current: Appearance): void {
  applyAppearance(current);
  for (const input of modes) input.checked = input.value === current.mode;
  const colors = current[current.mode];
  reset.disabled = COLOR_NAMES.every((name) => colors[name] === null);
  const ratio = contrastRatio(currentColor('text'), currentColor('background'));
  contrast.textContent = ratio < READABLE_CONTRAST ? CONTRAST_WARNING : '';
}

function showFields(): void {
  if (!appearance) return;
  for (const [name, field] of fields) {
    field.element.hidden = !isConfigurable(appearance, name);
    field.show(currentColor(name), name === 'accent' ? accentPresets(appearance.mode) : []);
  }
}

/** The colour in effect, which is the one of the theme unless it was changed. */
function currentColor(name: ColorName): string {
  return getComputedStyle(document.documentElement).getPropertyValue(COLOR_TOKENS[name]).trim();
}
