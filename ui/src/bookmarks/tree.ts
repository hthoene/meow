import type { Bookmark, BookmarkId, BookmarkList } from '../protocol.ts';

/** An entry as a line of a list in which folders open. */
export interface Row {
  entry: Bookmark;
  /** In how many open folders of the list it is. */
  depth: number;
  isOpen: boolean;
}

/** Finds the content of folders in the flat list of the core. */
export class BookmarkTree {
  readonly #entries: Map<BookmarkId, Bookmark>;
  readonly #children: Map<BookmarkId | null, Bookmark[]>;
  readonly #icons: string[];

  constructor({ entries, icons }: BookmarkList) {
    this.#entries = new Map(entries.map((entry) => [entry.id, entry]));
    this.#children = Map.groupBy(entries, ({ folder }) => folder);
    this.#icons = icons;
  }

  get(id: BookmarkId): Bookmark | undefined {
    return this.#entries.get(id);
  }

  /** The content of a folder, or of the top level for `null`. */
  childrenOf(folder: BookmarkId | null): Bookmark[] {
    return this.#children.get(folder) ?? [];
  }

  iconOf({ content }: Bookmark): string | null {
    if (content.type === 'folder' || content.icon === null) return null;
    return this.#icons[content.icon] ?? null;
  }

  /** The folders an entry is in, from the outside to the inside. */
  foldersOf(id: BookmarkId): Bookmark[] {
    const folders: Bookmark[] = [];
    let folder = this.get(id)?.folder ?? null;
    while (folder !== null) {
      const entry = this.get(folder);
      if (!entry) break;
      folders.unshift(entry);
      folder = entry.folder;
    }
    return folders;
  }

  /** Whether an entry is a folder or inside of it. */
  isWithin(id: BookmarkId, folder: BookmarkId): boolean {
    return id === folder || this.foldersOf(id).some((outer) => outer.id === folder);
  }

  /** Every folder in the order of the list. */
  folders(): Bookmark[] {
    const everything = new Set(this.#entries.keys());
    return this.rows(this.childrenOf(null), everything)
      .map(({ entry }) => entry)
      .filter(({ content }) => content.type === 'folder');
  }

  /** What a list with these entries shows while some folders are open. */
  rows(entries: Bookmark[], open: ReadonlySet<BookmarkId>): Row[] {
    const rows: Row[] = [];
    // Folders can lie deeper in each other than functions may call themselves.
    const waiting = entries.map((entry) => ({ entry, depth: 0 })).reverse();
    for (let next = waiting.pop(); next; next = waiting.pop()) {
      const { entry, depth } = next;
      const isOpen = entry.content.type === 'folder' && open.has(entry.id);
      rows.push({ entry, depth, isOpen });
      if (!isOpen) continue;
      for (const child of this.childrenOf(entry.id).toReversed()) {
        waiting.push({ entry: child, depth: depth + 1 });
      }
    }
    return rows;
  }
}

/** What an entry is called, also if the user removed its name. */
export function nameOf({ name, content }: Bookmark): string {
  return name || (content.type === 'page' ? content.url : '–');
}
