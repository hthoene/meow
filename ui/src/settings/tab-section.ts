import { byId } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { StartTabs, TabSettings } from '../protocol.ts';
import { Choice } from './choice.ts';
import { NumberField } from './number-field.ts';
import { createRow, createSegments, createSwitch } from './row.ts';

const MAX_DAYS = 90;

/** How tabs start, whether they form groups, when a second one opens and what stays of closed ones. */
export class TabSection {
  readonly #send: SendCommand;
  readonly #start: Choice<StartTabs>;
  readonly #loadPinned = createSwitch();
  readonly #group = createSwitch();
  readonly #avoid = createSwitch();
  readonly #reload = createSwitch();
  readonly #reloadRow = createRow('reloadLocal', this.#reload);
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
      createRow('loadPinned', this.#loadPinned),
      createRow('groupWebsites', this.#group),
      createRow('avoidDuplicates', this.#avoid),
      this.#reloadRow,
      createRow('keepClosed', this.#keep),
      this.#daysRow,
    );
    this.#start = new Choice<StartTabs>('start-tabs', (start) => {
      this.#change({ start });
    });
    this.#loadPinned.addEventListener('change', () => {
      this.#change({ loadPinned: this.#loadPinned.checked });
    });
    this.#group.addEventListener('change', () => {
      this.#change({ groupWebsites: this.#group.checked });
    });
    this.#avoid.addEventListener('change', () => {
      this.#change({ avoidDuplicates: this.#avoid.checked });
    });
    this.#reload.addEventListener('change', () => {
      this.#change({ reloadLocal: this.#reload.checked });
    });
    this.#keep.addEventListener('change', () => {
      this.#change({ keepClosed: this.#keep.checked });
    });
  }

  show(settings: TabSettings): void {
    this.#settings = settings;
    this.#start.show(settings.start);
    this.#loadPinned.checked = settings.loadPinned;
    this.#group.checked = settings.groupWebsites;
    this.#avoid.checked = settings.avoidDuplicates;
    this.#reload.checked = settings.reloadLocal;
    this.#reloadRow.hidden = !settings.avoidDuplicates;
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
