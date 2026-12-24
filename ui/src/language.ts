import { setAttribute, setLabel, setText } from './dom.ts';
import { de } from './languages/de.ts';
import { en, type Texts } from './languages/en.ts';
import type { BrowserAction } from './protocol.ts';

/** Every language of the interface by its tag. A new one is added here. */
export const LANGUAGES = { de, en } as const satisfies Record<string, Texts>;

export type LanguageTag = keyof typeof LANGUAGES;

export const LANGUAGE_TAGS = Object.keys(LANGUAGES) as LanguageTag[];

const FALLBACK: LanguageTag = 'en';

/** The data attributes with which the pages name their texts, and what each of them sets. */
const TEXT_TARGETS = {
  text: setText,
  label: (element: Element, text: string) => {
    setAttribute(element, 'aria-label', text);
  },
  tooltip: (element: Element, text: string) => {
    setAttribute(element, 'title', text);
  },
  placeholder: (element: Element, text: string) => {
    setAttribute(element, 'placeholder', text);
  },
};

/** A part of a text that names a shortcut, as in `[ Or press {newTab}.]`. */
const SHORTCUT_PART = /\[([^[\]{}]*)\{(\w+)\}([^[\]{}]*)\]/g;

type DescribeShortcut = (action: BrowserAction) => string | null;

let current: LanguageTag | null = null;
let describeShortcut: DescribeShortcut = () => null;

/** The texts in the language of the page. */
export function texts(): Texts {
  return LANGUAGES[current ?? FALLBACK];
}

/** The configured language, or `null` if Meow follows the system or does not know it. */
export function configuredLanguage(tag: string | null): LanguageTag | null {
  return LANGUAGE_TAGS.find((known) => known === tag) ?? null;
}

/** Decides between the configured language and the one of the system, such as `de-AT`. */
export function chooseLanguage(configured: string | null, system: string): LanguageTag {
  const [base = ''] = system.toLowerCase().split('-');
  return configuredLanguage(configured) ?? configuredLanguage(base) ?? FALLBACK;
}

/** Shows the page in the configured language. Returns whether the language changed. */
export function applyLanguage(configured: string | null): boolean {
  const next = chooseLanguage(configured, navigator.language);
  if (next === current) return false;
  current = next;
  document.documentElement.lang = next;
  showTexts();
  return true;
}

/** Writes the shortcuts into the texts that name them. A text leaves out one without keys. */
export function applyShortcuts(describe: DescribeShortcut): void {
  describeShortcut = describe;
  showTexts();
}

function showTexts(): void {
  for (const [name, show] of Object.entries(TEXT_TARGETS)) {
    for (const element of document.querySelectorAll<HTMLElement>(`[data-${name}]`)) {
      show(element, plainText(texts(), element.dataset[name] ?? ''));
    }
  }
}

/** Names another text for an element and shows it, also after the language changes. */
export function setTextName(element: HTMLElement, name: keyof Texts): void {
  element.dataset['text'] = name;
  setText(element, plainText(texts(), name));
}

/** Like `setTextName` for a button that only shows an icon. */
export function setLabelName(element: HTMLElement, name: keyof Texts): void {
  element.dataset['label'] = name;
  element.dataset['tooltip'] = name;
  setLabel(element, plainText(texts(), name));
}

/** Returns a text by the name used in a page. A wrong name is a programming error. */
export function plainText(from: Texts, name: string): string {
  const text = Object.entries(from).find(([key]) => key === name)?.[1];
  if (typeof text !== 'string') throw new Error(`There is no text named ${name}`);
  return text.replace(SHORTCUT_PART, (_, before: string, action: string, after: string) => {
    const keys = describeShortcut(action as BrowserAction);
    return keys === null ? '' : before + keys + after;
  });
}
