/** The texts of the view. It runs in documents of websites and takes no more with it than it needs. */

import type { Reason } from './problem.ts';

type Named = Extract<Reason, { name: string }>['is'];
type Plain = Exclude<Reason['is'], Named>;

export interface Texts {
  /** Of these texts. That of the system does not have to be one that numbers can be written in. */
  language: string;
  search: string;
  copy: string;
  copied: string;
  original: string;
  fold: string;
  unfold: string;
  keys: (count: string) => string;
  entries: (count: string) => string;
  elements: (count: string) => string;
  more: (count: string) => string;
  invalid: (format: string) => string;
  line: (number: string) => string;
  isOriginal: string;
  reasons: Record<Plain, string> & Record<Named, (name: string) => string>;
}

const en: Texts = {
  language: 'en',
  search: 'Search',
  copy: 'Copy',
  copied: 'Copied',
  original: 'Original text',
  fold: 'Fold',
  unfold: 'Unfold',
  keys: (count) => (count === '1' ? '1 key' : `${count} keys`),
  entries: (count) => (count === '1' ? '1 entry' : `${count} entries`),
  elements: (count) => (count === '1' ? '1 element' : `${count} elements`),
  more: (count) => `Show ${count} more characters`,
  invalid: (format) => `This is not valid ${format}.`,
  line: (number) => `Line ${number}`,
  isOriginal: 'This is the original text.',
  reasons: {
    empty: 'there is no content',
    moreText: 'there is more text after the end',
    extraComma: 'there is a comma after the last entry',
    openText: 'a closing quotation mark is missing',
    control: 'there is a control character in a text',
    quotes: 'a name in double quotation marks is missing',
    noValue: (name) => `there is no value after “${name}”`,
    noColon: (name) => `there is no colon after “${name}”`,
    noComma: (name) => `there is no comma before “${name}”`,
    badValue: (name) => `“${name}” is not a value`,
    badEscape: (name) => `“${name}” means nothing in a text`,
    openGroup: (name) => `this “${name}” is never closed`,
    noElement: 'there is no element',
    textOutside: 'there is text outside of the outermost element',
    secondElement: 'there is a second outermost element',
    noName: 'there is no name after “<”',
    ampersand: '“&” has to be written as “&amp;”',
    lateStart: 'something comes before “<?xml”',
    openPart: (name) => `“${name}” is never closed`,
    openElement: (name) => `“${name}” is not closed`,
    wrongEnd: (name) => `“${name}” is closed but was never opened`,
    attribute: (name) => `“${name}” has no value in quotation marks`,
    twice: (name) => `“${name}” is there twice`,
    entity: (name) => `“${name}” is unknown`,
  },
};

const de: Texts = {
  language: 'de',
  search: 'Suchen',
  copy: 'Kopieren',
  copied: 'Kopiert',
  original: 'Originaltext',
  fold: 'Einklappen',
  unfold: 'Ausklappen',
  keys: (count) => (count === '1' ? '1 Schlüssel' : `${count} Schlüssel`),
  entries: (count) => (count === '1' ? '1 Eintrag' : `${count} Einträge`),
  elements: (count) => (count === '1' ? '1 Element' : `${count} Elemente`),
  more: (count) => `${count} weitere Zeichen anzeigen`,
  invalid: (format) => `Das ist kein gültiges ${format}.`,
  line: (number) => `Zeile ${number}`,
  isOriginal: 'Das ist der Originaltext.',
  reasons: {
    empty: 'Es gibt keinen Inhalt',
    moreText: 'Nach dem Ende steht noch Text',
    extraComma: 'Nach dem letzten Eintrag steht ein Komma',
    openText: 'Ein schließendes Anführungszeichen fehlt',
    control: 'In einem Text steht ein Steuerzeichen',
    quotes: 'Ein Name in doppelten Anführungszeichen fehlt',
    noValue: (name) => `Nach „${name}“ fehlt der Wert`,
    noColon: (name) => `Nach „${name}“ fehlt der Doppelpunkt`,
    noComma: (name) => `Vor „${name}“ fehlt ein Komma`,
    badValue: (name) => `„${name}“ ist kein Wert`,
    badEscape: (name) => `„${name}“ bedeutet in einem Text nichts`,
    openGroup: (name) => `Diese „${name}“ wird nie geschlossen`,
    noElement: 'Es gibt kein Element',
    textOutside: 'Außerhalb des äußersten Elements steht Text',
    secondElement: 'Es gibt ein zweites äußerstes Element',
    noName: 'Nach „<“ fehlt der Name',
    ampersand: '„&“ muss als „&amp;“ geschrieben werden',
    lateStart: 'Vor „<?xml“ steht noch etwas',
    openPart: (name) => `„${name}“ wird nie geschlossen`,
    openElement: (name) => `„${name}“ ist nicht geschlossen`,
    wrongEnd: (name) => `„${name}“ wird geschlossen, aber nie geöffnet`,
    attribute: (name) => `„${name}“ hat keinen Wert in Anführungszeichen`,
    twice: (name) => `„${name}“ steht zweimal da`,
    entity: (name) => `„${name}“ ist unbekannt`,
  },
};

export function textsIn(language: string): Texts {
  return language.startsWith('de') ? de : en;
}

export function describe(reason: Reason, { reasons }: Texts): string {
  if ('name' in reason) return reasons[reason.is](reason.name);
  return reasons[reason.is];
}
