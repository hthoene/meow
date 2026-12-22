import { byId } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { StartTabs, TabSettings } from '../protocol.ts';
import { Choice } from './choice.ts';
import { NumberField } from './number-field.ts';
import { createRow, createSegments, createSwitch } from './row.ts';

const MAX_DAYS = 90;

/** How tabs start and what stays of closed ones. */
export class TabSection {
  readonly #send: SendCommand;
  readonly #start: Choice<StartTabs>;
  readonly #keep = createSwitch();
  readonly #days = new NumberField({
    id: 'closedDays',
    min: 1,
    max: MAX_DAYS,
    unit: '',
    onChange: (closedDays) => {
      this.#change({ closedDays });
    },
  });
  readonly #daysRow = createRow('closedDays', this.#days.input, this.#days.element);
  #settings: TabSettings | null = null;

  constructor(send: SendCommand) {
    this.#send = send;
    byId('tab-options', HTMLElement).append(
      createRow(
        'startTabs',
        createSegments('start-tabs', { continue: 'lastTabs', newTab: 'newTab' }),
      ),
      createRow('keepClosed', this.#keep),
      this.#daysRow,
    );
    this.#start = new Choice<StartTabs>('start-tabs', (start) => {
      this.#change({ start });
    });
    this.#keep.addEventListener('change', () => {
      this.#change({ keepClosed: this.#keep.checked });
    });
  }

  show(settings: TabSettings): void {
    this.#settings = settings;
    this.#start.show(settings.start);
    this.#keep.checked = settings.keepClosed;
    this.#days.show(settings.closedDays);
    this.#daysRow.hidden = !settings.keepClosed;
  }

  /** Writes the texts again after the language changed. */
  translate(): void {
    this.#days.describe(texts().closedDays, texts().days);
  }

  #change(change: Partial<TabSettings>): void {
    if (!this.#settings) return;
    this.show({ ...this.#settings, ...change });
    this.#send({ type: 'setTabSettings', settings: this.#settings });
  }
}
