import type { Tab, UiCommand, Zoom, ZoomStep } from '../src/protocol.ts';
import { aboutPage } from './websites.ts';

type PageState = Pick<Tab, 'media' | 'unresponsive'>;

const SIGNS = ['audible', 'muted', 'camera', 'microphone'] as const;

export const quietPage: PageState = {
  media: { audible: false, muted: false, camera: false, microphone: false },
  unresponsive: false,
};

/** `?signs=audible,,muted+audible,camera+microphone` for one tab after the other, `?hangs` for the first. */
export function addPageStates(tabs: Tab[], options: URLSearchParams): void {
  const signs = (options.get('signs') ?? '').split(',');
  tabs.forEach((tab, index) => {
    const own = (signs[index] ?? '').split(/[ +]/);
    const media = { ...quietPage.media };
    for (const sign of SIGNS) media[sign] = own.includes(sign);
    Object.assign(tab, { media, unresponsive: index === 0 && options.has('hangs') });
  });
}

/** The sizes that Chromium offers next to the usual one. */
const ZOOMS = [50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200];

export function zoomOf(percent: number): Zoom {
  return {
    percent,
    changed: percent !== 100,
    canEnlarge: percent !== ZOOMS.at(-1),
    canShrink: percent !== ZOOMS[0],
  };
}

function changeZoom({ percent }: Zoom, step: ZoomStep): Zoom {
  if (step === 'reset') return zoomOf(100);
  const next = ZOOMS[ZOOMS.indexOf(percent) + (step === 'enlarge' ? 1 : -1)];
  return zoomOf(next ?? percent);
}

/** What changes when the user controls the page of a tab, if anything does. */
export function changePage({ media, zoom }: Tab, command: UiCommand): Partial<Tab> | null {
  if (command.type === 'stop') return { loading: false };
  if (command.type === 'zoom') return { zoom: changeZoom(zoom, command.step) };
  if (command.type !== 'controlPage') return null;
  const { action } = command;
  if (action.type !== 'mute') return { unresponsive: false };
  return { media: { ...media, muted: action.muted } };
}

/** What a tab shows after the user typed something into the address bar. */
export function pageAt(input: string): Partial<Tab> {
  const url = URL.canParse(input) ? input : `https://${input}`;
  return { url, title: '', icon: null, canGoBack: true, ...aboutPage(url) };
}
