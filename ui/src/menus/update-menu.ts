import { texts } from '../language.ts';
import type { Updates } from '../protocol.ts';
import { nextStep, waitingVersion } from '../update-status.ts';
import { Menu } from './menu.ts';

const menu = new Menu((event) => {
  if (event.type === 'snapshot') show(event.state.updates);
  else if (event.type === 'updatesChanged') show(event.updates);
});

function show(updates: Updates): void {
  const version = waitingVersion(updates);
  const step = nextStep(updates.status);
  // Meow looks for updates while the menu is open too. The offer stays until there is another one.
  if (version === null || step === null) return;
  const name = `Meow ${version}`;
  const title = document.createElement('div');
  title.ariaHidden = 'true';
  title.textContent = name;
  const entry = menu.createEntry({ type: step }, texts().updateSteps[step]);
  const hint = describeStep(updates);
  if (hint !== null) {
    const small = document.createElement('small');
    small.textContent = hint;
    entry.append(small);
  }
  const group = document.createElement('div');
  group.role = 'group';
  group.ariaLabel = name;
  group.append(title, entry);
  menu.show(group);
}

function describeStep({ status }: Updates): string | null {
  if (status.type === 'ready') return texts().restartClosesTabs;
  return status.type === 'failed' ? texts().lastDownloadFailed : null;
}
