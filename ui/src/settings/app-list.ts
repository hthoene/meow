import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { InstalledApp } from '../protocol.ts';
import { fullName } from '../question.ts';
import { SiteIcon } from '../site-icon.ts';
import { createBox, createText } from './row.ts';

/** The installed websites, to open and remove them. Not there while nothing is installed. */
export class AppList {
  readonly #send: SendCommand;
  readonly #rows = createBox('meow-rows');
  readonly #element: HTMLElement;
  #apps: InstalledApp[] = [];

  constructor(send: SendCommand, section: HTMLElement) {
    this.#send = send;
    const title = createText('h3', 'body', '');
    title.dataset['text'] = 'installedApps';
    const hint = createText('p', 'caption', '');
    hint.dataset['text'] = 'installedAppsHint';
    this.#element = createBox('meow-group', createBox('', title, hint), this.#rows);
    this.#element.hidden = true;
    section.append(this.#element);
  }

  show(apps: InstalledApp[]): void {
    this.#apps = apps;
    this.#element.hidden = apps.length === 0;
    this.#rows.replaceChildren(...apps.map((app) => this.#createRow(app)));
  }

  /** Writes the texts again after the language changed. */
  translate(): void {
    this.show(this.#apps);
  }

  #createRow({ id, name, website, icon }: InstalledApp): HTMLElement {
    const image = new SiteIcon();
    image.element.classList.add('meow-app-icon');
    image.render(icon, 'globe');
    const title = createBox('meow-row-label');
    title.textContent = name;
    const address = createBox('s2g-form-field-hint');
    address.dir = 'ltr';
    address.textContent = fullName(website);
    const { open, remove, openApp, removeExtension } = texts();
    const buttons = createBox(
      'meow-row-buttons',
      this.#createButton(open, openApp(name), 'open', id),
      this.#createButton(remove, removeExtension(name), 'remove', id),
    );
    return createBox(
      's2g-setting-row meow-app-row',
      image.element,
      createBox('s2g-setting-row-text', title, address),
      createBox('s2g-setting-row-control', buttons),
    );
  }

  #createButton(
    text: string,
    label: string,
    type: 'open' | 'remove',
    id: InstalledApp['id'],
  ): HTMLButtonElement {
    const button = document.createElement('button');
    button.type = 'button';
    button.className = 's2g-button';
    button.textContent = text;
    button.setAttribute('aria-label', label);
    button.addEventListener('click', () => {
      this.#send({ type: 'apps', command: { type, id } });
    });
    return button;
  }
}
