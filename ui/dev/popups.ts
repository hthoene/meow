import type { Menu, Rect, UiCommand, UiEvent } from '../src/protocol.ts';

/** The menus that can open here, and whether their end is at the end of their button. */
const PAGES: Partial<Record<Menu, { page: string; atEnd: boolean }>> = {
  website: { page: 'website-card.html', atEnd: false },
  question: { page: 'question-card.html', atEnd: false },
  tabList: { page: 'tab-list.html', atEnd: true },
  accounts: { page: 'account-card.html', atEnd: true },
};
/** Distance to the edge of the window, in pixels. */
const EDGE = 8;

/** Opens menus above the page, as the browser does. */
export class Popups {
  readonly #frame = document.querySelector<HTMLIFrameElement>('#popup');
  #menu: Menu | null = null;
  readonly #broadcast: (event: UiEvent) => void;

  constructor(broadcast: (event: UiEvent) => void) {
    this.#broadcast = broadcast;
  }

  /** Without a second account, nothing is left to choose. */
  hear(event: UiEvent): void {
    if (event.type === 'accounts' && !event.menu?.accounts.length && this.#menu === 'accounts')
      this.#close();
  }

  run(command: UiCommand): void {
    if (command.type === 'openMenu') this.#open(command.menu, command.anchor.button);
    if (command.type === 'showQuestion') this.#open('question', command.place);
    if (command.type === 'answerQuestion') this.#close();
    if (command.type === 'activateTab') this.#close();
    if (command.type !== 'accounts') return;
    if (command.command.type === 'use' || command.command.type === 'add') this.#close();
  }

  #open(menu: Menu, { x, y, width, height }: Rect): void {
    const known = PAGES[menu];
    const frame = this.#frame;
    if (!known || !frame) return;
    this.#menu = menu;
    frame.hidden = false;
    // Until its size is known, the content has all the room that it may want.
    Object.assign(frame.style, { visibility: 'hidden', inlineSize: '100%', blockSize: '100%' });
    frame.src = known.page;
    frame.onload = () => {
      const body = frame.contentDocument?.body;
      if (!body || frame.hidden) return;
      frame.contentWindow?.addEventListener('blur', () => {
        this.#close();
      });
      new ResizeObserver(() => {
        const size = body.getBoundingClientRect();
        if (size.width === 0 || size.height === 0) return;
        const start = known.atEnd ? x + width - size.width : x;
        const left = Math.max(EDGE, Math.min(start, innerWidth - size.width - EDGE));
        Object.assign(frame.style, {
          visibility: '',
          inlineSize: `${String(size.width)}px`,
          blockSize: `${String(size.height)}px`,
          left: `${String(left)}px`,
          top: `${String(y + height)}px`,
        });
        frame.contentWindow?.focus();
      }).observe(body);
    };
    this.#broadcast({ type: 'menuShown', menu: { type: menu } as Shown });
  }

  #close(): void {
    if (!this.#frame || this.#frame.hidden) return;
    this.#frame.hidden = true;
    this.#menu = null;
    this.#broadcast({ type: 'menuShown', menu: null });
  }
}

type Shown = Extract<UiEvent, { type: 'menuShown' }>['menu'];
