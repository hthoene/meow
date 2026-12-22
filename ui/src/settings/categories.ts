import { byId } from '../dom.ts';

/**
 * The navigation between the categories of the settings, of which one is visible at a time. Every
 * section of the page is a category. The ID of the section is its address, as in
 * `meow://settings/#privacy`, and for Meow's own ones also the name of the text in the navigation.
 * A part after a slash belongs to the category.
 */
export class Categories {
  readonly #container = byId('categories', HTMLElement);
  readonly #list = byId('category-links', HTMLElement);
  readonly #links = new Map<HTMLElement, HTMLAnchorElement>();

  constructor() {
    for (const section of this.#container.querySelectorAll<HTMLElement>(':scope > section')) {
      this.#createLink(section).dataset['text'] = section.id;
    }
    addEventListener('hashchange', () => {
      this.#show().focus();
      scrollTo(0, 0);
    });
    this.#show();
  }

  /** Adds a category at the end, or renames it if it is already there. */
  add(section: HTMLElement, name: string): void {
    const title = this.#links.get(section)?.firstElementChild ?? this.#createLink(section);
    title.textContent = name;
    if (section.isConnected) return;
    this.#container.append(section);
    this.#show();
  }

  remove(section: HTMLElement): void {
    this.#links.get(section)?.parentElement?.remove();
    this.#links.delete(section);
    section.remove();
    this.#show();
  }

  /** Creates the link to a category and returns the element for its name. */
  #createLink(section: HTMLElement): HTMLElement {
    const item = document.createElement('li');
    const link = document.createElement('a');
    const title = document.createElement('span');
    section.tabIndex = -1;
    link.className = 's2g-sidebar-item';
    link.href = `#${section.id}`;
    link.append(title);
    item.append(link);
    this.#list.append(item);
    this.#links.set(section, link);
    return title;
  }

  /** Shows the category in the address, or the first one if there is none with this name. */
  #show(): HTMLElement {
    const sections = [...this.#links.keys()];
    const id = location.hash.slice(1).split('/')[0];
    const current = sections.find((section) => section.id === id) ?? sections[0];
    if (!current) throw new Error('The page has no categories');
    for (const [section, link] of this.#links) {
      section.hidden = section !== current;
      if (section === current) link.setAttribute('aria-current', 'page');
      else link.removeAttribute('aria-current');
    }
    return current;
  }
}
