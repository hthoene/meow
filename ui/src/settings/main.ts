import {
  applyAppearance,
  COLOR_NAMES,
  COLOR_TOKENS,
  isConfigurable,
  type ColorName,
} from '../appearance.ts';
import { byId } from '../dom.ts';
import { connectHost } from '../host.ts';
import {
  applyLanguage,
  configuredLanguage,
  LANGUAGE_TAGS,
  LANGUAGES,
  texts,
  type LanguageTag,
} from '../language.ts';
import { ADDRESS_WIDTH } from '../layout-widths.ts';
import type {
  AddressBarWidth,
  Appearance,
  BrowserState,
  ColorMode,
  Layout,
  ModuleSettings,
  TabPlacement,
  UiEvent,
} from '../protocol.ts';
import { AddOnInstaller } from './add-on-installer.ts';
import { AddOnSection } from './add-on-section.ts';
import { Categories } from './categories.ts';
import { contrastRatio } from './color.ts';
import { Choice } from './choice.ts';
import { ColorField } from './color-field.ts';
import { DownloadSection } from './download-section.ts';
import { ExtensionSection } from './extension-section.ts';
import { ImportSection } from './import-section.ts';
import { ModuleSection } from './module-section.ts';
import { accentPresets } from './palette.ts';
import { PrivacySection } from './privacy-section.ts';
import { ProfileSection } from './profile-section.ts';
import { createRow, createSegments, createSwitch } from './row.ts';
import { SearchSection } from './search-section.ts';
import { AppList } from './app-list.ts';
import { ShortcutSection } from './shortcut-section.ts';
import { SystemSection } from './system-section.ts';
import { TabSection } from './tab-section.ts';
import { UpdateSection } from './update-section.ts';
import { WebsiteSection } from './website-section.ts';

const READABLE_CONTRAST = 4.5;
/** The value of the language option that stands for `null`. */
const SYSTEM = 'system';

const page = byId('settings', HTMLElement);
const reset = byId('reset', HTMLButtonElement);
const addressWidth = byId('address-width', HTMLInputElement);
const addressWidthField = byId('address-width-field', HTMLElement);
const addressWidthValue = byId('address-width-value', HTMLElement);
const bookmarkBar = createSwitch();
const bookmarkBarRow = createRow('bookmarksBar', bookmarkBar);
const contrast = byId('contrast', HTMLElement);
const categories = new Categories();
const modules = new Map<string, ModuleSection>();
let appearance: Appearance | null = null;
let sending = false;

const send = connectHost(receive);
const fields = new Map(COLOR_NAMES.map((name) => [name, createField(name)]));
byId('colors', HTMLElement).append(...[...fields.values()].map((field) => field.element));
const privacy = new PrivacySection(send);
const downloads = new DownloadSection(send);
const extensions = new ExtensionSection(send);
const addOns = new AddOnSection(send);
const installer = new AddOnInstaller(send);
const profiles = new ProfileSection(send);
const search = new SearchSection(send);
const shortcuts = new ShortcutSection(send);
const tabSection = new TabSection(send);
const updates = new UpdateSection(send);
const websites = new WebsiteSection(send);
const system = new SystemSection(send);
const apps = new AppList(send, byId('system', HTMLElement));
const imports = new ImportSection(send);
const mode = new Choice<ColorMode>('mode', (value) => {
  if (appearance) change({ ...appearance, mode: value });
  showFields();
});
const tabs = new Choice<TabPlacement>('tabs', (value) => {
  changeLayout({ tabs: value });
});
const addressBar = new Choice<AddressBarWidth>('address-bar', (value) => {
  changeLayout({ addressBar: value });
});
byId('languages', HTMLElement).append(
  ...createSegments('language', { [SYSTEM]: 'systemLanguage' }).children,
  ...LANGUAGE_TAGS.map(createLanguageOption),
);
const language = new Choice<LanguageTag | typeof SYSTEM>('language', (value) => {
  if (appearance) change({ ...appearance, language: value === SYSTEM ? null : value });
  showFields();
});
addressWidth.min = String(ADDRESS_WIDTH.min);
addressWidth.max = String(ADDRESS_WIDTH.max);
addressWidth.step = String(ADDRESS_WIDTH.step);
addressWidth.addEventListener('input', () => {
  changeLayout({ centeredAddressWidth: addressWidth.valueAsNumber });
});
byId('layout-options', HTMLElement).append(bookmarkBarRow);
bookmarkBar.addEventListener('change', () => {
  changeLayout({ bookmarkBar: bookmarkBar.checked });
});
reset.addEventListener('click', () => {
  if (!appearance) return;
  change({ ...appearance, [appearance.mode]: { accent: null, background: null, text: null } });
  showFields();
});
send({ type: 'ready' });

function receive(event: UiEvent): void {
  switch (event.type) {
    case 'snapshot':
      showState(event.state);
      return;
    case 'modulesChanged':
      showModules(event.modules);
      return;
    case 'externalExtensionsChanged':
      extensions.show(event.extensions);
      return;
    case 'extensionSettingsChanged':
      extensions.showSettings(event.settings);
      return;
    case 'addOnsChanged':
      addOns.show(event.addOns);
      return;
    case 'addOnInstallationChanged':
      installer.show(event.installation);
      return;
    case 'shortcutsChanged':
    case 'shortcutPressed':
      shortcuts.receive(event);
      return;
    case 'profilesChanged':
      profiles.show(event.profiles);
      return;
    case 'passwordAnswered':
      profiles.receiveAnswer(event.action, event.problem);
      return;
    case 'downloadSettingsChanged':
      downloads.show(event.settings, event.folder);
      return;
    case 'decidedWebsites':
      websites.show(event.websites);
      return;
    case 'updatesChanged':
      updates.show(event.updates);
      return;
    case 'visitedPagesCounted':
    case 'cacheMeasured':
    case 'browsingDataCleared':
      privacy.receive(event);
      return;
    case 'otherProfilesFound':
    case 'passwordFileChosen':
    case 'importFinished':
      imports.receive(event);
      return;
    case 'defaultBrowserChanged':
      system.show(event.browser);
      return;
    case 'apps':
      apps.show(event.apps);
      return;
    default:
      // While someone edits here, this page is ahead of what the browser reports back.
      if (!document.hasFocus()) receiveOwnChange(event);
  }
}

/** Shows what was changed in the settings of another window. */
function receiveOwnChange(event: UiEvent): void {
  if (event.type === 'tabSettingsChanged') tabSection.show(event.settings);
  if (event.type === 'searchSettingsChanged') search.show(event.settings);
  if (event.type === 'privacyChanged') privacy.show(event.privacy);
  if (event.type === 'appearanceChanged') {
    appearance = event.appearance;
    showAppearance(appearance);
    showFields();
  }
}

function showState(state: BrowserState): void {
  if (state.profiles.current === null) limitToPrivateWindow();
  else {
    system.start(state.platform);
    send({ type: 'apps', command: { type: 'list' } });
  }
  shortcuts.start(state.platform, state.shortcuts);
  search.show(state.search);
  privacy.show(state.privacy);
  downloads.show(state.downloadSettings, state.downloadFolder);
  appearance = state.appearance;
  showAppearance(appearance);
  showFields();
  extensions.showSettings(state.extensionSettings);
  extensions.show(state.externalExtensions);
  addOns.show(state.addOns);
  showModules(state.modules);
  tabSection.show(state.tabSettings);
  updates.show(state.updates);
  page.hidden = false;
  profiles.show(state.profiles);
  installer.show(state.addOnInstallation);
  privacy.openRequested();
}

/** Leaves out what belongs to stored profiles or to all of Meow. */
function limitToPrivateWindow(): void {
  byId('private-hint', HTMLElement).hidden = false;
  search.limitToPrivateWindow();
  privacy.limitToPrivateWindow();
  bookmarkBarRow.remove();
  for (const id of ['profiles', 'websites', 'extensions', 'shortcuts', 'system', 'updates']) {
    const section = document.getElementById(id);
    if (section) categories.remove(section);
  }
}

function createField(name: ColorName): ColorField {
  return new ColorField({
    name,
    onChange: (color) => {
      if (!appearance) return;
      const colors = { ...appearance[appearance.mode], [name]: color };
      change({ ...appearance, [appearance.mode]: colors });
    },
  });
}

/** Offers a language under its own name, so that everyone finds theirs. */
function createLanguageOption(tag: LanguageTag): HTMLLabelElement {
  const option = document.createElement('label');
  const input = document.createElement('input');
  option.lang = tag;
  input.type = 'radio';
  input.name = 'language';
  input.value = tag;
  option.append(input, LANGUAGES[tag].languageName);
  return option;
}

function showModules(all: ModuleSettings[]): void {
  addOns.showSettings(all.filter(({ area }) => area === 'addOn'));
  for (const module of all) {
    if (module.area === 'addOn') continue;
    const section = modules.get(module.id) ?? new ModuleSection(module, send);
    if (modules.has(module.id)) section.show(module);
    modules.set(module.id, section);
    if (module.area === 'tabs') byId('tabs', HTMLElement).append(section.element);
    else categories.add(section.element, module.name);
  }
}

function changeLayout(layout: Partial<Layout>): void {
  if (appearance) change({ ...appearance, layout: { ...appearance.layout, ...layout } });
}

/** Applies a change here at once and sends at most one message per frame. */
function change(next: Appearance): void {
  appearance = next;
  showAppearance(next);
  if (sending) return;
  sending = true;
  requestAnimationFrame(() => {
    sending = false;
    if (appearance) send({ type: 'setAppearance', appearance });
  });
}

function showAppearance(current: Appearance): void {
  applyAppearance(current);
  if (applyLanguage(current.language)) {
    document.title = texts().settings;
    for (const [name, field] of fields) field.describe(texts().colors[name]);
    extensions.translate();
    addOns.translate();
    privacy.translate();
    profiles.translate();
    search.translate();
    shortcuts.translate();
    tabSection.translate();
    updates.translate();
    websites.translate();
    system.translate();
    apps.translate();
    imports.translate();
  }
  language.show(configuredLanguage(current.language) ?? SYSTEM);
  mode.show(current.mode);
  tabs.show(current.layout.tabs);
  addressBar.show(current.layout.addressBar);
  showAddressWidth(current.layout);
  bookmarkBar.checked = current.layout.bookmarkBar;
  const colors = current[current.mode];
  reset.disabled = COLOR_NAMES.every((name) => colors[name] === null);
  const ratio = contrastRatio(currentColor('text'), currentColor('background'));
  contrast.textContent = ratio < READABLE_CONTRAST ? texts().contrastWarning : '';
}

function showAddressWidth(layout: Layout): void {
  addressWidthField.hidden = layout.addressBar !== 'centered';
  addressWidth.value = String(layout.centeredAddressWidth ?? ADDRESS_WIDTH.default);
  addressWidthValue.textContent = `${addressWidth.value} px`;
  addressWidth.setAttribute('aria-valuetext', texts().pixels(addressWidth.valueAsNumber));
}

function showFields(): void {
  if (!appearance) return;
  for (const [name, field] of fields) {
    field.element.hidden = !isConfigurable(appearance, name);
    field.show(currentColor(name), name === 'accent' ? accentPresets(appearance.mode) : []);
  }
}

/** The colour in effect, which is the one of the theme unless it was changed. */
function currentColor(name: ColorName): string {
  return getComputedStyle(document.documentElement).getPropertyValue(COLOR_TOKENS[name]).trim();
}
