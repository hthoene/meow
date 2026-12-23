import { applyAppearance } from '../appearance.ts';
import { byId, setText } from '../dom.ts';
import { connectHost } from '../host.ts';
import { applyLanguage, texts } from '../language.ts';
import type {
  Appearance,
  FindBar,
  FindCommand,
  FindInput,
  FindResult,
  UiEvent,
} from '../protocol.ts';

/** The tab whose page the bar searches. */
const id = Number(location.hash.slice(1));
const bar = byId('bar', HTMLElement);
const text = byId('text', HTMLInputElement);
const status = byId('result', HTMLElement);
const steps = {
  previous: byId('previous', HTMLButtonElement),
  next: byId('next', HTMLButtonElement),
};
const close = byId('close', HTMLButtonElement);
let result: FindResult | null = null;
let input: FindInput | null = null;
let isShown = false;
let takesKeys = false;
// Chromium drops all keys for a page before its first picture. The browser collects them until the bar asks
// for the focus.
new PerformanceObserver((_, observer) => {
  observer.disconnect();
  takesKeys = true;
  askForFocus();
}).observe({ type: 'paint', buffered: true });

const sendCommand = connectHost(receive);

function send(command: FindCommand): void {
  sendCommand({ type: 'find', id, command });
}

function receive(event: UiEvent): void {
  if (event.type === 'findBar' && event.bar.id === id) open(event.bar);
  if (event.type === 'findBarFocused' && event.id === id) select();
  if (event.type === 'findResultChanged' && event.id === id) showResult(event.result);
  if (event.type === 'appearanceChanged') adapt(event.appearance);
}

function open(content: FindBar): void {
  adapt(content.appearance);
  input = content.input;
  text.value = input.text;
  showResult(content.result);
  select(input.isSelected ? 0 : input.text.length);
  if (!isShown) {
    isShown = true;
    const width = parseFloat(getComputedStyle(bar).maxInlineSize);
    send({ type: 'show', width, height: Math.ceil(bar.getBoundingClientRect().height) });
  }
  askForFocus();
}

function askForFocus(): void {
  if (takesKeys && input) send({ type: 'focus', input });
}

function adapt(appearance: Appearance): void {
  applyAppearance(appearance);
  applyLanguage(appearance.language);
  showResult(result);
}

/** Selects the text from this character on. */
function select(start = 0): void {
  text.focus();
  text.setSelectionRange(start, text.value.length);
}

function showResult(next: FindResult | null): void {
  result = next;
  const { count, current } = next ?? { count: 0, current: 0 };
  const found = count > 0 ? texts().matchPosition(current, count) : texts().noMatches;
  setText(status, next ? found : '');
  steps.previous.disabled = steps.next.disabled = count === 0;
}

text.addEventListener('input', () => {
  send({ type: 'search', text: text.value });
});

for (const type of ['previous', 'next'] as const) {
  steps[type].addEventListener('click', () => {
    send({ type });
  });
}

close.addEventListener('click', () => {
  send({ type: 'close' });
});

// The text keeps the focus, so that Enter goes on after a click.
bar.addEventListener('mousedown', (event) => {
  if (event.target !== text) event.preventDefault();
});

document.addEventListener('keydown', (event) => {
  if (event.isComposing) return;
  if (event.key === 'Escape') send({ type: 'close' });
  if (event.key === 'Enter' && event.target === text) {
    send({ type: event.shiftKey ? 'previous' : 'next' });
  }
});

send({ type: 'describe' });
