/** Shows a JSON or XML document with colours, line numbers and groups that can be folded. */

import { formatOf, type Format } from './document-kind.ts';
import { create } from './elements.ts';
import { Finder, type Found, type Step } from './finder.ts';
import { RowPainter, type Content } from './paint-row.ts';
import { attempt, Problem } from './problem.ts';
import { readJson } from './read-json.ts';
import { readLines } from './read-lines.ts';
import { readXml } from './read-xml.ts';
import { MOST_ROWS, TooLong, type Rows } from './rows.ts';
import { selectedText } from './selected-text.ts';
import { Sheet } from './sheet.ts';
import { describe, textsIn, type Texts } from './texts.ts';
import { jsonTokens, plainTokens, xmlTokens } from './tokens.ts';
import { Tools } from './tools.ts';

/** Chromium cuts off pages that are higher, in pixels of the screen. */
const MOST_PIXELS = 30_000_000;

export interface Source {
  text: string;
  /** The type from the website or the browser, such as `application/json`. */
  kind: string;
  address: string;
  language: string;
  /** Opens the search bar of the browser. */
  search: () => void;
}

export class View {
  private readonly source: Source;
  private readonly format: Format;
  private readonly body: HTMLElement;
  private readonly main = create('main', 'meow-json-xml');
  private readonly tools: Tools;
  private readonly problem: Problem | null;
  private readonly structured: Rows | null;
  private readonly finder: Finder;
  private texts: Texts;
  private painter: RowPainter;
  private sheet: Sheet;
  private isDrawing = false;

  constructor(source: Source, body: HTMLElement) {
    this.source = source;
    this.body = body;
    this.texts = textsIn(source.language);
    document.documentElement.lang = this.texts.language;
    this.format = formatOf(source.kind, source.address);
    const read = this.format === 'XML' ? readXml : readJson;
    const result = attempt(() => read(source.text));
    this.problem = result instanceof Problem ? result : null;
    this.structured = result instanceof Problem ? null : result;
    if (this.structured && this.structured.length * devicePixelRatio > MOST_ROWS)
      throw new TooLong();
    [this.painter, this.sheet] = this.createSheet(this.structured === null);
    this.finder = new Finder(source.text, this.sheet);
    this.tools = new Tools(this.texts, {
      search: source.search,
      // The replacement for it is missing on pages without encryption.
      // eslint-disable-next-line @typescript-eslint/no-deprecated
      copy: () => document.execCommand('copy'),
      showOriginal:
        this.structured &&
        ((isShown) => {
          this.showOriginal(isShown);
        }),
    });
  }

  show(): void {
    this.main.append(...this.createExplanation(), this.sheet.element);
    this.body.replaceChildren(this.tools.element, this.main);
    this.sheet.resize();
    if (this.sheet.height * devicePixelRatio > MOST_PIXELS) throw new TooLong();
    addEventListener(
      'scroll',
      () => {
        this.drawSoon();
      },
      { passive: true },
    );
    new ResizeObserver(() => {
      this.sheet.resize();
    }).observe(this.main);
    addEventListener('resize', () => {
      this.drawSoon();
    });
    addEventListener('beforeprint', () => {
      this.sheet.drawForPrint();
    });
    addEventListener('afterprint', () => {
      this.sheet.renew();
    });
    document.addEventListener('copy', (event) => {
      this.copy(event);
    });
  }

  find(wanted: string, step: Step): Found {
    return this.finder.find(wanted, step);
  }

  stopFinding(isKept: boolean): void {
    this.finder.stop(isKept);
  }

  /** The search bar is where the symbols are. */
  makeRoom(isNeeded: boolean): void {
    this.tools.element.hidden = isNeeded;
  }

  speak(language: string): void {
    const texts = textsIn(language);
    if (texts === this.texts) return;
    this.texts = texts;
    document.documentElement.lang = texts.language;
    this.painter.texts = texts;
    this.tools.rename(texts);
    this.main.replaceChildren(...this.createExplanation(), this.sheet.element);
    this.sheet.renew();
  }

  private createSheet(isOriginal: boolean): [RowPainter, Sheet] {
    const { text } = this.source;
    const rows = isOriginal || !this.structured ? readLines(text) : this.structured;
    const coloured = this.format === 'XML' ? xmlTokens : jsonTokens;
    const content: Content = {
      text,
      rows,
      tokens: isOriginal ? plainTokens : coloured,
      describeGroup: (row, texts) => this.describeGroup(rows, row, texts),
      problemAt: this.problem?.at ?? null,
    };
    const painter = new RowPainter(content, this.texts, {
      toggle: (row) => {
        this.sheet.toggle(row);
      },
      showWhole: (row) => {
        this.sheet.showWhole(row);
      },
    });
    const sheet = new Sheet(painter);
    sheet.onChange = () => {
      this.finder.mark();
    };
    return [painter, sheet];
  }

  private describeGroup(rows: Rows, row: number, texts: Texts): string {
    const count = rows.entries(row).toLocaleString(texts.language);
    if (this.format === 'XML') return texts.elements(count);
    const isList = this.source.text.charAt(rows.end(row) - 1) === '[';
    return isList ? texts.entries(count) : texts.keys(count);
  }

  private showOriginal(isShown: boolean): void {
    const place = this.sheet.firstVisiblePlace();
    const former = this.sheet;
    [this.painter, this.sheet] = this.createSheet(isShown);
    former.element.replaceWith(this.sheet.element);
    this.sheet.resize();
    this.finder.use(this.sheet);
    this.goTo(place);
  }

  private goTo(place: number): void {
    const row = this.painter.content.rows.at(place);
    if (row === 0) {
      scrollTo({ top: 0, behavior: 'instant' });
    } else {
      this.sheet.reveal(place);
      this.sheet.row(row)?.scrollIntoView({ behavior: 'instant', block: 'start' });
    }
    this.sheet.draw();
  }

  private createExplanation(): HTMLElement[] {
    const { problem, texts } = this;
    if (!problem) return [];
    const { rows } = this.painter.content;
    let row = rows.at(problem.at);
    while (row > 0 && rows.number(row) === 0) row -= 1;
    const number = rows.number(row).toLocaleString(texts.language);
    const line = create('button', 'meow-json-xml-line', texts.line(number));
    line.type = 'button';
    line.addEventListener('click', () => {
      this.sheet.reveal(problem.at);
      const wrong = this.sheet.row(rows.at(problem.at));
      wrong?.scrollIntoView({ behavior: 'instant', block: 'center' });
      this.sheet.draw();
    });
    const explanation = create(
      'p',
      'meow-json-xml-problem',
      create('strong', '', texts.invalid(this.format)),
      ' ',
      line,
      `: ${describe(problem.reason, texts)}. ${texts.isOriginal}`,
    );
    explanation.role = 'status';
    return [explanation];
  }

  private copy(event: ClipboardEvent): void {
    const isEverything = getSelection()?.isCollapsed !== false;
    const { text } = this.source;
    const copied = isEverything ? text : selectedText(this.sheet, text);
    if (copied === null) return;
    event.clipboardData?.setData('text/plain', copied);
    event.preventDefault();
  }

  private drawSoon(): void {
    if (this.isDrawing) return;
    this.isDrawing = true;
    requestAnimationFrame(() => {
      this.isDrawing = false;
      this.sheet.draw();
    });
  }
}
