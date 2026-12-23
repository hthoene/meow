import { byId } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { setTextName, texts } from '../language.ts';
import type { HttpsMode, Privacy, SecureDns, UiEvent } from '../protocol.ts';
import { BrowsingDataRow } from './browsing-data.ts';
import { CheckedField } from './checked-field.ts';
import { Choice } from './choice.ts';
import { createRow, createSegments, createSwitch, type SettingName } from './row.ts';
import { isDnsServer, parseSite } from './site.ts';

/** The settings that are either on or off, with the name of their texts. */
const SWITCHES = {
  blockThirdPartyCookies: 'blockCookies',
  sendOptOut: 'optOut',
  hideLocalAddresses: 'localAddresses',
  safeBrowsing: 'safeBrowsing',
  preloadPages: 'preload',
  checkSpelling: 'spelling',
  detectNetworkSignIn: 'networkSignIn',
} as const satisfies Partial<Record<keyof Privacy, SettingName>>;

type SwitchKey = keyof typeof SWITCHES;
type ExceptionKey = 'cookieExceptions' | 'httpExceptions';

/** The settings against tracking and for connections that Meow opens on its own. */
export class PrivacySection {
  readonly #send: SendCommand;
  readonly #switches = new Map<SwitchKey, HTMLInputElement>();
  readonly #cookieExceptions = this.#createExceptions('cookieExceptions');
  readonly #httpExceptions = this.#createExceptions('httpExceptions');
  readonly #dnsServer = this.#createDnsServer();
  readonly #optOut = this.#createSwitchRow('sendOptOut');
  readonly #secureDnsRow = createRow(
    'secureDns',
    createSegments('secure-dns', { automatic: 'automatic', custom: 'custom', off: 'off' }),
  );
  readonly #browsingData: BrowsingDataRow;
  readonly #https: Choice<HttpsMode>;
  readonly #secureDns: Choice<SecureDns>;
  #privacy: Privacy | null = null;

  constructor(send: SendCommand) {
    this.#send = send;
    this.#browsingData = new BrowsingDataRow(send);
    byId('protection', HTMLElement).append(
      this.#createSwitchRow('blockThirdPartyCookies'),
      this.#cookieExceptions.element,
      createRow(
        'https',
        createSegments('https', { automatic: 'automatic', ask: 'ask', off: 'off' }),
      ),
      this.#httpExceptions.element,
      this.#optOut,
      this.#createSwitchRow('hideLocalAddresses'),
    );
    byId('connections', HTMLElement).append(
      this.#createSwitchRow('safeBrowsing'),
      this.#secureDnsRow,
      this.#dnsServer.element,
      this.#createSwitchRow('preloadPages'),
      this.#createSwitchRow('checkSpelling'),
      this.#createSwitchRow('detectNetworkSignIn'),
    );
    this.#https = new Choice<HttpsMode>('https', (https) => {
      this.#change({ https });
    });
    this.#secureDns = new Choice<SecureDns>('secure-dns', (secureDns) => {
      this.#change({ secureDns });
    });
  }

  /** Leaves out what applies to all profiles, and what private windows do not leave behind anyway. */
  limitToPrivateWindow(): void {
    this.#browsingData.remove();
    for (const row of [this.#optOut, this.#secureDnsRow, this.#dnsServer.element]) row.remove();
  }

  receive(event: UiEvent): void {
    this.#browsingData.receive(event);
  }

  /** Opens the dialog that the address asks for. */
  openRequested(): void {
    this.#browsingData.openRequested();
  }

  /** Writes the texts again after the language changed. */
  translate(): void {
    this.#browsingData.translate();
  }

  /** Without a key for it, Google Safe Browsing cannot be turned on. */
  showSafeBrowsing(isAvailable: boolean): void {
    const input = this.#switches.get('safeBrowsing');
    if (!input) return;
    input.disabled = !isAvailable;
    setTextName(
      byId('safeBrowsing-hint', HTMLElement),
      isAvailable ? 'safeBrowsingHint' : 'safeBrowsingUnavailable',
    );
  }

  show(privacy: Privacy): void {
    this.#privacy = privacy;
    for (const [key, input] of this.#switches) input.checked = privacy[key] && !input.disabled;
    this.#https.show(privacy.https);
    this.#secureDns.show(privacy.secureDns);
    this.#cookieExceptions.show(privacy.cookieExceptions.join('\n'));
    this.#httpExceptions.show(privacy.httpExceptions.join('\n'));
    this.#dnsServer.show(privacy.dnsServer ?? '');
    // Exceptions only mean something while there is a rule.
    this.#cookieExceptions.element.hidden = !privacy.blockThirdPartyCookies;
    this.#httpExceptions.element.hidden = privacy.https === 'off';
    this.#dnsServer.element.hidden = privacy.secureDns !== 'custom';
  }

  #change(change: Partial<Privacy>): void {
    if (!this.#privacy) return;
    const privacy = { ...this.#privacy, ...change };
    this.show(privacy);
    this.#send({ type: 'setPrivacy', privacy });
  }

  #createSwitchRow(key: SwitchKey): HTMLElement {
    const input = createSwitch();
    this.#switches.set(key, input);
    input.addEventListener('change', () => {
      this.#change({ [key]: input.checked });
    });
    return createRow(SWITCHES[key], input);
  }

  /** Websites, one in each line. */
  #createExceptions(key: ExceptionKey): CheckedField {
    const control = document.createElement('textarea');
    control.className = 's2g-textarea';
    control.dataset['autoGrow'] = 'true';
    control.dataset['placeholder'] = 'onePerLine';
    control.rows = 1;
    return new CheckedField({
      name: key,
      control,
      onChange: (value) => {
        const lines = value.split('\n').filter((line) => line.trim() !== '');
        const sites = lines.map(parseSite);
        this.#change({ [key]: [...new Set(sites.filter((site) => site !== null))] });
        const invalid = lines.find((_, index) => sites[index] === null);
        return invalid === undefined ? '' : texts().siteError(invalid.trim());
      },
    });
  }

  #createDnsServer(): CheckedField {
    const control = document.createElement('input');
    control.type = 'text';
    control.className = 's2g-text-field';
    control.placeholder = 'https://dns.example/dns-query';
    return new CheckedField({
      name: 'dnsServer',
      control,
      onChange: (value) => {
        const server = value.trim();
        const isValid = isDnsServer(server);
        if (isValid || server === '') this.#change({ dnsServer: server || null });
        return isValid ? '' : texts().dnsServerError;
      },
    });
  }
}
