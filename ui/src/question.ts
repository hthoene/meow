import { texts } from './language.ts';
import type { PageQuestion, Permission, QuestionTopic, WebsiteName } from './protocol.ts';

const PERMISSION_ICONS: Partial<Record<Permission, string>> = {
  popups: 'popup',
  camera: 'camera',
  cameraMovement: 'camera',
  microphone: 'microphone',
  location: 'location',
  notifications: 'bell',
};

/** One thing that a page wants. */
export interface Wish {
  icon: string;
  text: string;
  /** What it is about, such as the address of a link. */
  details?: string;
}

export function iconOf(permission: Permission): string {
  return PERMISSION_ICONS[permission] ?? 'permission';
}

export function wishesOf(topic: QuestionTopic): Wish[] {
  const { permissions, openLink, openLinkWith } = texts();
  if (topic.type === 'program') {
    const text = topic.program === null ? openLink : openLinkWith(topic.program);
    return [{ icon: 'external', text, details: topic.address }];
  }
  return topic.permissions.map((permission) => ({
    icon: iconOf(permission),
    text: permissions[permission],
  }));
}

/** The name of a website, whose domain stands out. */
export function createName({ before, domain }: WebsiteName): (Element | string)[] {
  const strong = document.createElement('strong');
  strong.textContent = domain;
  return [before, strong];
}

export function fullName({ before, domain }: WebsiteName): string {
  return before + domain;
}

/** The whole question as a sentence, for assistive technology. */
export function describeQuestion({ website, around, topic }: PageQuestion): string {
  const all = texts();
  const parts = [website ? fullName(website) : all.thisPage];
  if (around) parts.push(all.embeddedIn(fullName(around)));
  parts.push(
    `${all.wantsTo}: ${wishesOf(topic)
      .map(({ text }) => text)
      .join(', ')}`,
  );
  return parts.join(' ');
}
