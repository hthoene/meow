import { applyAppearance } from '../appearance.ts';
import { byId } from '../dom.ts';
import { connectHost } from '../host.ts';
import { applyLanguage } from '../language.ts';
import type { Appearance, SuggestionCommand, SuggestionList, UiEvent } from '../protocol.ts';
import { createSuggestionRow, createTypedRow } from './row.ts';

const rows = byId('suggestions', HTMLUListElement);
const sendToHost = connectHost(receive);
let list: SuggestionList | null = null;
/** The position in the list, or null for what the user has typed. */
let selected: number | null = null;

sendToHost({ type: 'ready' });

function receive(event: UiEvent): void {
  switch (event.type) {
    case 'snapshot':
      adapt(event.state.appearance);
      send({ type: 'describe' });
      return;
    case 'appearanceChanged':
      adapt(event.appearance);
      return;
    case 'suggestions':
      if (event.list.number !== list?.number) selected = null;
      list = event.list;
      show(list);
      return;
    case 'suggestionSelected':
      selected = event.index;
      markSelected();
  }
}

function send(command: SuggestionCommand): void {
  sendToHost({ type: 'suggestions', command });
}

function adapt(appearance: Appearance): void {
  applyAppearance(appearance);
  applyLanguage(appearance.language);
}

function show(current: SuggestionList): void {
  const entries = current.entries.map((entry) => createSuggestionRow(entry, current));
  rows.replaceChildren(createTypedRow(current), ...entries);
  markSelected();
  // The window is not visible before this, so nothing may wait for a frame.
  const { height } = rows.getBoundingClientRect();
  send({ type: 'drawn', number: current.number, height });
}

function markSelected(): void {
  const position = selected === null ? 0 : selected + 1;
  for (const [index, row] of [...rows.children].entries()) {
    row.ariaSelected = String(index === position);
  }
}

rows.addEventListener('mousedown', (event) => {
  event.preventDefault();
});

rows.addEventListener('click', ({ target }) => {
  const row = target instanceof Element ? target.closest('li') : null;
  if (!row || !list) return;
  const position = [...rows.children].indexOf(row);
  const index = position === 0 ? null : position - 1;
  const { number } = list;
  const removes = target instanceof Element && target.closest('button') !== null;
  if (removes && index !== null) send({ type: 'remove', number, index });
  else send({ type: 'choose', number, index });
});
