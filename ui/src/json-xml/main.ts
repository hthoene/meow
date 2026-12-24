/** Runs in a document of JSON or XML, which Meow hands over with the interface of `DocumentViewer`. */

import { applyAppearance } from '../appearance.ts';
import type { Appearance } from '../protocol.ts';
import type { Found, Step } from './finder.ts';
import { TooLong } from './rows.ts';
import { View } from './view.ts';

/** What the browser hands over. */
interface Page {
  text: string;
  kind: string;
  address: string;
  body: HTMLElement;
  appearance: Appearance;
  language: string;
  search: () => void;
}

/** What the browser calls. */
interface Handler {
  find: (text: string, step: Step) => Found;
  stopFinding: (isKept: boolean) => void;
  makeRoom: (isNeeded: boolean) => void;
  changeAppearance: (appearance: Appearance, language: string) => void;
}

/** Returns null if the document is too long for a page, which then stays as it was. */
export function show(page: Page): Handler | null {
  try {
    return createView(page);
  } catch (error) {
    if (error instanceof TooLong) return null;
    throw error;
  }
}

function createView(page: Page): Handler {
  applyAppearance(page.appearance);
  const view = new View(page, page.body);
  view.show();
  return {
    find: (text, step) => view.find(text, step),
    stopFinding: (isKept) => {
      view.stopFinding(isKept);
    },
    makeRoom: (isNeeded) => {
      view.makeRoom(isNeeded);
    },
    changeAppearance: (appearance, language) => {
      applyAppearance(appearance);
      view.speak(language);
    },
  };
}
