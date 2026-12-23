import { texts } from '../language.ts';
import { Menu } from '../menus/menu.ts';
import type { BookmarkCommand, BookmarkMenu, UiCommand } from '../protocol.ts';

/** What the user can do with an entry of the bookmarks bar. The main menu does the rest. */
const menu = new Menu(
  (event) => {
    if (event.type === 'bookmarkMenu') show(event.menu);
  },
  toCommand({ type: 'describeMenu' }),
);

function show({ topic, list }: BookmarkMenu): void {
  if (topic.type !== 'actions') return;
  const { id } = topic;
  const hasContent = list.entries.some(({ folder }) => folder === id);
  menu.showContext(
    menu.createEntry(toCommand({ type: 'requestMenu', topic: { type: 'edit', id } }), texts().edit),
    menu.createEntry(
      toCommand(
        hasContent
          ? { type: 'requestMenu', topic: { type: 'remove', id } }
          : { type: 'remove', id },
      ),
      texts().remove,
    ),
  );
}

function toCommand(command: BookmarkCommand): UiCommand {
  return { type: 'bookmarks', command };
}
