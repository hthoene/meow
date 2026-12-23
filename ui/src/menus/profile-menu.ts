import { texts } from '../language.ts';
import { createDrawing, createLock, createMark, profileName } from '../profiles/mark.ts';
import { EYE_CROSSED, PLUS } from '../profiles/symbols.ts';
import type { ProfileEntry, Profiles, UiCommand } from '../protocol.ts';
import { Menu } from './menu.ts';

const SLIDERS =
  'M4 7.5h8m5 0h3M4 16.5h3m5 0h8M17 7.5a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0zm-5 9a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0z';

const menu = new Menu((event) => {
  if (event.type === 'snapshot') show(event.state.profiles);
  else if (event.type === 'profilesChanged') show(event.profiles);
});

function show({ current, all, protected: locked }: Profiles): void {
  const divider = document.createElement('hr');
  divider.className = 's2g-divider';
  const profiles = document.createElement('div');
  profiles.role = 'group';
  profiles.ariaLabel = texts().profiles;
  profiles.append(
    ...all.map((profile) => {
      const entry = createProfile(profile, profile.id === current);
      if (locked.includes(profile.id)) entry.append(createLock());
      return entry;
    }),
  );
  menu.show(
    profiles,
    divider,
    createEntry(createDrawing(EYE_CROSSED), texts().openPrivateWindow, {
      type: 'openPrivateWindow',
    }),
    createEntry(createDrawing(PLUS), texts().newProfile, {
      type: 'openSettings',
      place: 'newProfile',
    }),
    createEntry(createDrawing(SLIDERS), texts().manageProfiles, {
      type: 'openSettings',
      place: 'profiles',
    }),
  );
}

function createProfile(profile: ProfileEntry, isCurrent: boolean): HTMLButtonElement {
  const entry = createEntry(createMark(profile), profileName(profile), {
    type: 'switchProfile',
    id: profile.id,
  });
  entry.role = 'menuitemradio';
  entry.ariaChecked = String(isCurrent);
  return entry;
}

function createEntry(picture: Element, name: string, command: UiCommand): HTMLButtonElement {
  const title = document.createElement('span');
  title.textContent = name;
  const entry = menu.createEntry(command, picture, title);
  entry.className = 'meow-entry';
  return entry;
}
