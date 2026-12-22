import { byId, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { UpdateChannel, UpdateMode, Updates, UpdateSettings } from '../protocol.ts';
import { describeUpdate, UpdateAction } from '../update-status.ts';
import { Choice } from './choice.ts';
import { NumberField } from './number-field.ts';
import { createRow, createSegments } from './row.ts';

const MAX_HOURS = 168;
const MAX_KILOBYTES = 1_000_000;
const KILOBYTES_STEP = 100;

/** The installed version, what is known about a new one, and how Meow gets it. */
export class UpdateSection {
  readonly #send: SendCommand;
  readonly #version = byId('update-version', HTMLElement);
  readonly #status = byId('update-status', HTMLElement);
  readonly #options = byId('update-options', HTMLElement);
  readonly #action: UpdateAction;
  readonly #interval = new NumberField({
    id: 'checkInterval',
    min: 1,
    max: MAX_HOURS,
    unit: 'h',
    onChange: (checkIntervalHours) => {
      this.#change({ checkIntervalHours });
    },
  });
  readonly #limit = new NumberField({
    id: 'speedLimit',
    min: 0,
    max: MAX_KILOBYTES,
    step: KILOBYTES_STEP,
    unit: 'kB/s',
    onChange: (maxKilobytesPerSecond) => {
      this.#change({ maxKilobytesPerSecond });
    },
  });
  readonly #intervalRow = createRow('checkInterval', this.#interval.input, this.#interval.element);
  readonly #limitRow = createRow('speedLimit', this.#limit.input, this.#limit.element);
  readonly #mode: Choice<UpdateMode>;
  readonly #channel: Choice<UpdateChannel>;
  #updates: Updates | null = null;

  constructor(send: SendCommand) {
    this.#send = send;
    this.#action = new UpdateAction(byId('update-action', HTMLButtonElement), send);
    this.#options.append(
      createRow(
        'updateMode',
        createSegments('update-mode', {
          automatic: 'automatic',
          notify: 'notifyOnly',
          off: 'off',
        }),
      ),
      createRow(
        'updateChannel',
        createSegments('update-channel', { stable: 'stable', beta: 'beta' }),
      ),
      this.#intervalRow,
      this.#limitRow,
    );
    this.#mode = new Choice<UpdateMode>('update-mode', (mode) => {
      this.#change({ mode });
    });
    this.#channel = new Choice<UpdateChannel>('update-channel', (channel) => {
      this.#change({ channel });
    });
  }

  show(updates: Updates): void {
    // While someone edits here, this page is ahead of what the browser reports back.
    const settings = document.hasFocus() ? this.#updates?.settings : undefined;
    this.#updates = { ...updates, settings: settings ?? updates.settings };
    this.#render(this.#updates);
  }

  /** Writes the texts again after the language changed. */
  translate(): void {
    this.#interval.describe(texts().checkInterval);
    this.#limit.describe(texts().speedLimit);
    if (this.#updates) this.#render(this.#updates);
  }

  #render(updates: Updates): void {
    const { version, settings, status } = updates;
    setText(this.#version, `Meow ${version}`);
    setText(this.#status, describeUpdate(updates));
    this.#action.show(status);
    this.#options.hidden = status.type === 'impossible';
    this.#mode.show(settings.mode);
    this.#channel.show(settings.channel);
    this.#interval.show(settings.checkIntervalHours);
    this.#limit.show(settings.maxKilobytesPerSecond);
    // Both are only about what Meow does without being asked.
    this.#intervalRow.hidden = settings.mode === 'off';
    this.#limitRow.hidden = settings.mode !== 'automatic';
  }

  #change(change: Partial<UpdateSettings>): void {
    if (!this.#updates) return;
    const settings = { ...this.#updates.settings, ...change };
    this.#updates = { ...this.#updates, settings };
    this.#render(this.#updates);
    this.#send({ type: 'setUpdateSettings', settings });
  }
}
