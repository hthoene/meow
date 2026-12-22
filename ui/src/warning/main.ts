import { applyAppearance } from '../appearance.ts';
import { byId, setText } from '../dom.ts';
import { connectHost } from '../host.ts';
import { applyLanguage, texts } from '../language.ts';
import type { UiEvent, Warning } from '../protocol.ts';

/**
 * A page could ask for a double click where the button to continue is going to be, and open a dangerous
 * website with the first one.
 */
const IGNORED_MILLISECONDS = 700;

const page = byId('warning', HTMLElement);
const leave = byId('leave', HTMLButtonElement);
const id = Number(location.search.slice(1));
let warning: Warning | null = null;
let shownAt = Infinity;

const send = connectHost(receive);
leave.addEventListener('click', () => {
  send({ type: 'leaveWarning', id });
});
byId('continue', HTMLButtonElement).addEventListener('click', () => {
  if (performance.now() - shownAt > IGNORED_MILLISECONDS) send({ type: 'ignoreWarning', id });
});
send({ type: 'ready' });
send({ type: 'describeWarning', id });

function receive(event: UiEvent): void {
  switch (event.type) {
    case 'snapshot':
      showAppearance(event.state.appearance);
      break;
    case 'appearanceChanged':
      showAppearance(event.appearance);
      break;
    case 'warning':
      if (event.warning.id !== id) return;
      warning = event.warning;
      break;
    case 'warningIgnored':
      // The website takes the place of the warning, so that the way back does not lead here again.
      if (event.id === id) location.replace(event.address);
      return;
    default:
      return;
  }
  show();
}

function showAppearance(appearance: Parameters<typeof applyAppearance>[0]): void {
  applyAppearance(appearance);
  applyLanguage(appearance.language);
}

function show(): void {
  if (!warning) return;
  const { site, threat, source, continueMinutes } = warning;
  document.title = texts().dangerousWebsite;
  setText(byId('site', HTMLElement), site);
  setText(byId('reason', HTMLElement), texts().threats[threat]);
  setText(byId('source', HTMLElement), texts().warningSource(source));
  setText(byId('duration', HTMLElement), texts().continueDuration(continueMinutes));
  if (!page.hidden) return;
  page.hidden = false;
  shownAt = performance.now();
  leave.focus();
}
