import { connectSelect } from '@slop2gether/theme/components/select.mjs';
import { byId } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { SearchEngine, SearchSettings } from '../protocol.ts';
import { CheckedField } from './checked-field.ts';
import { createRow, createSwitch } from './row.ts';
import { isSearchAddress } from './site.ts';

/** The names that are the same in every language, in the order of the list. */
const ENGINES = {
  google: 'Google',
  duckDuckGo: 'DuckDuckGo',
  startpage: 'Startpage',
  ecosia: 'Ecosia',
  bing: 'Bing',
} as const satisfies Record<Exclude<SearchEngine, 'own'>, string>;

/** Where the address bar and the context menu of pages search. */
export class SearchSection {
  readonly #send: SendCommand;
  readonly #engine = document.createElement('select');
  readonly #own = new Option('', 'own');
  readonly #picker: ReturnType<typeof connectSelect>;
  readonly #ownAddress = this.#createOwnAddress();
  readonly #completes = createSwitch();
  readonly #completesRow = createRow('completedAddresses', this.#completes);
  readonly #suggests = createSwitch();
  readonly #suggestsRow = createRow('searchSuggestions', this.#suggests);
  #settings: SearchSettings | null = null;

  constructor(send: SendCommand) {
    this.#send = send;
    this.#engine.className = 's2g-select meow-search-engine';
    this.#engine.append(
      ...Object.entries(ENGINES).map(([value, name]) => new Option(name, value)),
      this.#own,
    );
    byId('search-options', HTMLElement).append(
      createRow('searchEngine', this.#engine),
      this.#ownAddress.element,
      this.#completesRow,
      this.#suggestsRow,
    );
    this.#picker = connectSelect(this.#engine);
    this.#engine.addEventListener('change', () => {
      this.#change({ engine: this.#engine.value as SearchEngine });
    });
    this.#completes.addEventListener('change', () => {
      this.#change({ completes: this.#completes.checked });
    });
    this.#suggests.addEventListener('change', () => {
      this.#change({ suggests: this.#suggests.checked });
    });
  }

  /** Private windows know no websites to complete, and letters typed there never go to a search engine. */
  limitToPrivateWindow(): void {
    this.#completesRow.remove();
    this.#suggestsRow.remove();
  }

  show(settings: SearchSettings): void {
    this.#settings = settings;
    this.#engine.value = settings.engine;
    this.#picker.update();
    this.#completes.checked = settings.completes;
    this.#suggests.checked = settings.suggests;
    this.#ownAddress.show(settings.ownAddress ?? '');
    const isOwn = settings.engine === 'own';
    this.#ownAddress.element.hidden = !isOwn;
    // It is not known how to ask an own one.
    this.#suggestsRow.hidden = isOwn;
  }

  /** Writes the texts again after the language changed. */
  translate(): void {
    this.#own.text = texts().ownSearchEngine;
    this.#picker.update();
  }

  #change(change: Partial<SearchSettings>): void {
    if (!this.#settings) return;
    const settings = { ...this.#settings, ...change };
    this.show(settings);
    this.#send({ type: 'setSearchSettings', settings });
  }

  #createOwnAddress(): CheckedField {
    const control = document.createElement('input');
    control.type = 'text';
    control.className = 's2g-text-field';
    control.placeholder = 'https://search.example/?q=%s';
    return new CheckedField({
      name: 'searchAddress',
      control,
      onChange: (value) => {
        const address = value.trim();
        const isValid = isSearchAddress(address);
        if (isValid || address === '') this.#change({ ownAddress: address || null });
        return isValid || address === '' ? '' : texts().searchAddressError;
      },
    });
  }
}
