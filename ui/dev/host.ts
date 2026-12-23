/** Plays the browser core for work on the interface. It is never part of a build. */
import type { HostChannel } from '../src/host.ts';
import type {
  AddOn,
  AddOnInstallation,
  BrowserState,
  Download,
  ExternalExtension,
  ModuleSetting,
  Profiles,
  Tab,
  UiCommand,
  UiEvent,
  Updates,
} from '../src/protocol.ts';
import { Groups } from './groups.ts';
import { answerHistory, settingsUrl } from './history.ts';
import { usePassword } from './passwords.ts';
import { changeZoom, createInstallation, createState, createTab, openTab } from './sample.ts';
import { createWarning, isAboutWarning, pageOf, warningUrl } from './warnings.ts';

declare global {
  interface Window {
    connectMeow?: (page: Window) => HostChannel;
  }
}

const options = new URLSearchParams(location.search);
const loadTime = Number(options.get('load') ?? '1500');
const bar = document.querySelector<HTMLIFrameElement>('#bar');
const page = document.querySelector<HTMLIFrameElement>('#page');
const channels = new Map<Window, HostChannel>();
const state: BrowserState = createState(options);
const groups = new Groups(state, { broadcast, activate });
const warning = createWarning(options);

window.connectMeow = (frame) => {
  const channel: HostChannel = {
    onmessage: null,
    send: (message) => {
      const command = JSON.parse(message) as UiCommand;
      setTimeout(() => {
        if (command.type === 'ready') post(channel, { type: 'snapshot', state });
        else run(command);
      });
    },
  };
  channels.set(frame, channel);
  return channel;
};
if (bar) bar.src = 'index.html';
if (warning) openWarning(warningUrl(warning));
showPage();

function post(channel: HostChannel, event: UiEvent): void {
  channel.onmessage?.(JSON.stringify(event));
  updateTitle();
}

/** Settings name their tab themselves, in the language of the interface. */
function updateTitle(): void {
  const tab = state.tabs.find((open) => open.id === state.activeTab);
  const title = page?.contentDocument?.title;
  if (!tab?.url.startsWith('meow:') || !title || !page.src.endsWith(pageOf(tab.url))) return;
  if (tab.title !== title) update(tab, { title });
}

function broadcast(event: UiEvent): void {
  for (const channel of channels.values()) post(channel, event);
}

function run(command: UiCommand): void {
  if (isAboutWarning(command)) {
    answerWarning(command.type);
    return;
  }
  switch (command.type) {
    case 'resized':
      resize(command);
      return;
    case 'newTab':
      open(createTab('', ''));
      broadcast({ type: 'focusAddressBar' });
      return;
    case 'openSettings':
      open(createTab('', settingsUrl(command.place)));
      return;
    case 'closeTab':
      close(command.id);
      return;
    case 'activateTab':
      activate(command.id);
      return;
    case 'moveTab':
      move(command.id, command.before);
      return;
    case 'setAppearance':
      state.appearance = command.appearance;
      broadcast({ type: 'appearanceChanged', appearance: state.appearance });
      return;
    case 'setExtensionEnabled':
      switchExtension(command.id, command.enabled);
      return;
    case 'removeExtension':
      changeExternal(state.externalExtensions.filter(({ id }) => id !== command.id));
      return;
    case 'setExtensionSettings':
      state.extensionSettings = command.settings;
      broadcast({ type: 'extensionSettingsChanged', settings: state.extensionSettings });
      return;
    case 'setPrivacy':
      state.privacy = command.privacy;
      broadcast({ type: 'privacyChanged', privacy: state.privacy });
      return;
    case 'toggleMaximizeWindow':
      state.window.maximized = !state.window.maximized;
      broadcast({ type: 'windowChanged', window: state.window });
      return;
    default:
      runForAll(command);
      if ('id' in command && typeof command.id === 'number') runOnTab(command.id, command);
  }
}

/** What concerns more than one window. */
function runForAll(command: UiCommand): void {
  runOnProfiles(command);
  runOnPasswords(command);
  runOnUpdates(command);
  runOnDownloads(command);
  runOnModules(command);
  runOnAddOns(command);
  answerHistory(command).forEach(broadcast);
  groups.run(command);
  if (command.type === 'pinTab') pin(command.id, command.pinned);
}

function runOnProfiles(command: UiCommand): void {
  switch (command.type) {
    case 'createProfile': {
      const { all } = state.profiles;
      const id = Math.max(...all.map((profile) => profile.id)) + 1;
      changeProfiles({ all: [...all, { id, look: command.look }] });
      return;
    }
    case 'changeProfile':
      changeProfiles({
        all: state.profiles.all.map((profile) =>
          profile.id === command.id ? { ...profile, look: command.look } : profile,
        ),
      });
      return;
    case 'deleteProfile':
      changeProfiles({ all: state.profiles.all.filter(({ id }) => id !== command.id) });
      return;
    case 'switchProfile':
      changeProfiles({ current: command.id });
      return;
    case 'setProfileOptions':
      changeProfiles({ options: command.options });
      return;
  }
}

function runOnDownloads(command: UiCommand): void {
  switch (command.type) {
    case 'clearDownloads':
      changeDownloads([]);
      return;
    case 'controlDownload':
      if (command.action === 'remove' || command.action === 'discard') {
        changeDownloads(state.downloads.filter(({ id }) => id !== command.id));
      }
      return;
    case 'setDownloadSettings':
      state.downloadSettings = command.settings;
      broadcast({
        type: 'downloadSettingsChanged',
        settings: state.downloadSettings,
        folder: state.downloadFolder,
      });
      return;
  }
}

function changeDownloads(downloads: Download[]): void {
  state.downloads = downloads;
  broadcast({ type: 'downloadsChanged', downloads });
}

function runOnUpdates(command: UiCommand): void {
  switch (command.type) {
    case 'setUpdateSettings':
      changeUpdates({ settings: command.settings });
      return;
    case 'checkForUpdate':
      changeUpdates({ status: { type: 'checking' } });
      setTimeout(() => {
        changeUpdates({ status: { type: 'upToDate' } });
      }, loadTime);
      return;
    case 'installUpdate':
      changeUpdates({ status: { type: 'downloading', version: '0.2.0' } });
      setTimeout(() => {
        changeUpdates({ status: { type: 'ready', version: '0.2.0' } });
      }, loadTime);
      return;
  }
}

function changeUpdates(change: Partial<Updates>): void {
  state.updates = { ...state.updates, ...change };
  broadcast({ type: 'updatesChanged', updates: state.updates });
}

function runOnPasswords(command: UiCommand): void {
  const result = usePassword(command, state.profiles);
  if (!result) return;
  if (result.answer.problem === null) changeProfiles({ protected: result.locked });
  setTimeout(() => {
    broadcast(result.answer);
  }, 500);
}

function changeProfiles(change: Partial<Profiles>): void {
  state.profiles = { ...state.profiles, ...change };
  broadcast({ type: 'profilesChanged', profiles: state.profiles });
}

function openWarning(url: string): void {
  const tab = createTab('', url);
  openTab(state, tab);
  state.activeTab = tab.id;
}

function answerWarning(type: UiCommand['type']): void {
  if (!warning) return;
  if (type === 'describeWarning') broadcast({ type: 'warning', warning });
  if (type === 'leaveWarning' && state.activeTab !== null) close(state.activeTab);
  if (type === 'ignoreWarning')
    broadcast({ type: 'warningIgnored', id: warning.id, address: 'page.html' });
}

function switchExtension(id: string, enabled: boolean): void {
  changeExternal(
    state.externalExtensions.map((extension) =>
      extension.id === id ? { ...extension, enabled, isQuestion: false } : extension,
    ),
  );
}

function changeExternal(extensions: ExternalExtension[]): void {
  state.externalExtensions = extensions;
  broadcast({ type: 'externalExtensionsChanged', extensions });
}

function runOnModules(command: UiCommand): void {
  switch (command.type) {
    case 'setModuleSetting':
      changeModule(command.module, (setting) =>
        setting.key === command.key ? { ...setting, value: command.value } : setting,
      );
      return;
    case 'resetModuleSettings':
      changeModule(command.module, (setting) => ({ ...setting, value: setting.default }));
      return;
    case 'pressModuleButton':
      pressButton(command.module);
      return;
  }
}

function runOnAddOns(command: UiCommand): void {
  switch (command.type) {
    case 'chooseAddOn':
      changeInstallation(createInstallation(options));
      return;
    case 'declineAddOn':
      changeInstallation({ type: 'idle' });
      return;
    case 'acceptAddOn':
      changeInstallation({ type: 'done', name: 'Page notes', version: '1.2' });
      return;
    case 'setAddOnEnabled':
      changeAddOns(command.id, (addOn) => [
        { ...addOn, state: command.enabled ? 'running' : 'off' },
      ]);
      return;
    case 'restartAddOn':
      changeAddOns(command.id, (addOn) => [{ ...addOn, state: 'running' }]);
      return;
    case 'removeAddOn':
      changeAddOns(command.id, () => []);
      return;
  }
}

function changeInstallation(installation: AddOnInstallation): void {
  state.addOnInstallation = installation;
  broadcast({ type: 'addOnInstallationChanged', installation });
}

function changeAddOns(id: string, change: (addOn: AddOn) => AddOn[]): void {
  state.addOns = state.addOns.flatMap((addOn) => (addOn.id === id ? change(addOn) : [addOn]));
  broadcast({ type: 'addOnsChanged', addOns: state.addOns });
}

function pressButton(module: string): void {
  state.moduleButtons = state.moduleButtons.map((button) =>
    button.module === module ? { ...button, checked: !button.checked } : button,
  );
  broadcast({ type: 'moduleButtonsChanged', buttons: state.moduleButtons });
}

function changeModule(id: string, change: (setting: ModuleSetting) => ModuleSetting): void {
  state.modules = state.modules.map((module) =>
    module.id === id ? { ...module, settings: module.settings.map(change) } : module,
  );
  broadcast({ type: 'modulesChanged', modules: state.modules });
}

/** The interface gets the whole window only while the tabs are at the side. */
function resize({ height, left, right }: Extract<UiCommand, { type: 'resized' }>): void {
  const px = (value: number) => `${String(value)}px`;
  if (bar) bar.style.blockSize = left + right > 0 ? '100%' : px(height);
  if (!page) return;
  page.style.inset = `${px(height)} ${px(right)} 0 ${px(left)}`;
  page.style.inlineSize = `calc(100% - ${px(left + right)})`;
  page.style.blockSize = `calc(100% - ${px(height)})`;
}

function runOnTab(id: number, command: UiCommand): void {
  const tab = state.tabs.find((open) => open.id === id);
  if (!tab) return;
  if (command.type === 'stop') update(tab, { loading: false });
  if (command.type === 'reload') load(tab);
  if (command.type === 'zoom') update(tab, { zoom: changeZoom(tab.zoom, command.step) });
  if (command.type === 'answerProgramQuestion') update(tab, { program: null });
  if (command.type === 'navigate') {
    const url = URL.canParse(command.input) ? command.input : `https://${command.input}`;
    load(Object.assign(tab, { url, title: '', icon: null, canGoBack: true }));
  }
}

function load(tab: Tab): void {
  update(tab, { loading: true });
  setTimeout(() => {
    update(tab, { loading: false });
  }, loadTime);
}

function update(tab: Tab, change: Partial<Tab>): void {
  Object.assign(tab, change);
  broadcast({ type: 'tabUpdated', tab });
  groups.arrange();
}

function open(tab: Tab): void {
  openTab(state, tab);
  broadcast({ type: 'tabOpened', tab, index: state.tabs.length - 1 });
  activate(tab.id);
}

function close(id: number): void {
  const index = state.tabs.findIndex((tab) => tab.id === id);
  if (index < 0) return;
  state.tabs.splice(index, 1);
  broadcast({ type: 'tabClosed', id });
  groups.arrange();
  const next = state.tabs[index] ?? state.tabs.at(-1);
  if (state.activeTab === id && next) activate(next.id);
}

function move(id: number, before: number | null): void {
  const index = state.tabs.findIndex((tab) => tab.id === id);
  const [tab] = state.tabs.splice(index, 1);
  if (!tab) return;
  const place = groups.placeOf(tab, before) ?? index;
  state.tabs.splice(place, 0, tab);
  broadcast({ type: 'tabMoved', id, index: place });
}

function pin(id: number, pinned: boolean): void {
  const tab = state.tabs.find((open) => open.id === id);
  if (!tab) return;
  update(tab, { pinned });
  const first = state.tabs.find((open) => !open.pinned && open.id !== id);
  move(id, first?.id ?? null);
}

function activate(id: number): void {
  state.activeTab = id;
  broadcast({ type: 'tabActivated', id });
  showPage();
}

function showPage(): void {
  const url = state.tabs.find((tab) => tab.id === state.activeTab)?.url;
  if (page) page.src = url?.startsWith('meow:') ? pageOf(url) : 'page.html';
}
