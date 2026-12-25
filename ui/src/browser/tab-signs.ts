import { createIcon, setAttribute, setIcon, setLabel } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { Tab } from '../protocol.ts';

type Sound = 'none' | 'playing' | 'muted';

/** What tabs show about the camera, the microphone and their sound. */
interface Signs {
  /** The symbol of the device in use. */
  recording: 'camera' | 'microphone' | null;
  sound: Sound;
}

function signsOf(tabs: readonly Tab[]): Signs {
  const has = (isMeant: (tab: Tab) => boolean): boolean => tabs.some(isMeant);
  const microphone = has(({ media }) => media.microphone) ? 'microphone' : null;
  let sound: Sound = 'none';
  if (has(({ media }) => media.audible && !media.muted)) sound = 'playing';
  else if (has(({ media }) => media.muted)) sound = 'muted';
  return { recording: has(({ media }) => media.camera) ? 'camera' : microphone, sound };
}

/** How many of these tabs show a sign, which keeps them a little wider. */
export function countSigned(tabs: readonly Tab[]): number {
  return tabs.filter(
    ({ media }) => media.audible || media.muted || media.camera || media.microphone,
  ).length;
}

/** How many signs a folded group of these tabs shows. */
export function countSigns(tabs: readonly Tab[]): number {
  const { recording, sound } = signsOf(tabs);
  return Number(recording !== null) + Number(sound !== 'none');
}

/** Says in words what the signs show, or nothing. */
export function describeSigns(tabs: readonly Tab[]): string {
  const { recording, sound } = signsOf(tabs);
  const language = texts();
  const parts: string[] = [];
  if (recording === 'microphone') parts.push(language.usesMicrophone);
  if (recording === 'camera') {
    const hasBoth = tabs.some(({ media }) => media.microphone);
    parts.push(hasBoth ? language.usesCameraAndMicrophone : language.usesCamera);
  }
  if (sound !== 'none') parts.push(sound === 'muted' ? language.isMuted : language.playsSound);
  return parts.join('\n');
}

/**
 * The signs of a tab, or of a folded group for all of its tabs. The one for the sound is a button above the
 * tab, because a button cannot contain another one. Most tabs never need any.
 */
export class TabSigns {
  readonly #tab: HTMLElement;
  /** Keeps the room for all signs in the row of icon and title. */
  readonly #room = document.createElement('span');
  readonly #recording = createIcon('camera');
  readonly #button = document.createElement('button');
  #tabs: readonly Tab[] = [];

  /** The signs stand behind `previous`. */
  constructor(tab: HTMLElement, previous: HTMLElement, send: SendCommand) {
    this.#tab = tab;
    this.#room.className = 'meow-tab-signs';
    this.#recording.classList.add('meow-tab-recording');
    this.#button.type = 'button';
    this.#button.tabIndex = -1;
    this.#button.className = 'meow-tab-sound';
    this.#button.append(createIcon('sound'));
    previous.after(this.#room);
    this.#button.addEventListener('click', () => {
      const muted = signsOf(this.#tabs).sound === 'playing';
      for (const { id, media } of this.#tabs) {
        const isMeant = muted ? media.audible && !media.muted : media.muted;
        if (isMeant) send({ type: 'controlPage', id, action: { type: 'mute', muted } });
      }
    });
  }

  render(tabs: readonly Tab[]): void {
    this.#tabs = tabs;
    const { recording, sound } = signsOf(tabs);
    this.#tab.toggleAttribute('data-signs', recording !== null || sound !== 'none');
    this.#tab.toggleAttribute('data-recording', recording !== null);
    if (recording === null) {
      this.#recording.remove();
    } else {
      setIcon(this.#recording, recording);
      this.#room.prepend(this.#recording);
    }
    if (sound === 'none') {
      this.#button.remove();
      this.#tab.removeAttribute('data-sound');
      return;
    }
    const { muteTab, unmuteTab, muteTabs, unmuteTabs } = texts();
    const isOne = tabs.length === 1;
    const isMuted = sound === 'muted';
    setAttribute(this.#tab, 'data-sound', sound);
    setIcon(this.#button, isMuted ? 'muted' : 'sound');
    if (isMuted) setLabel(this.#button, isOne ? unmuteTab : unmuteTabs);
    else setLabel(this.#button, isOne ? muteTab : muteTabs);
    if (!this.#button.parentElement) this.#tab.firstElementChild?.after(this.#button);
  }
}
