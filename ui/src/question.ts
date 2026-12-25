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

export type DialogTopic = Extract<
  QuestionTopic,
  { type: 'message' | 'leave' | 'switchAccount' | 'signIn' }
>;
type WishTopic = Exclude<QuestionTopic, DialogTopic>;

/** Whether something waits for the answer, and the user cannot go on there without one. */
export function isDialog(topic: QuestionTopic): topic is DialogTopic {
  return ['message', 'leave', 'switchAccount', 'signIn'].includes(topic.type);
}

/** What is before and behind the name in the title. */
function titleOf(topic: DialogTopic): readonly [string, string] {
  const { titles } = texts();
  if (topic.type === 'signIn') return topic.isProxy ? titles.signInToProxy : titles.signIn;
  return titles[topic.type];
}

/** The icon that stands for a question in front of the address. */
export function iconOfTopic(topic: QuestionTopic): string {
  if (isDialog(topic)) return topic.type === 'signIn' ? 'permission' : 'message';
  return wishesOf(topic)[0]?.icon ?? 'permission';
}

export function wishesOf(topic: WishTopic): Wish[] {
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

/** The website that asks, or the account that opens. */
function subjectOf({ topic, website }: PageQuestion): WebsiteName {
  if (topic.type === 'switchAccount') return { before: '', domain: topic.to };
  return website ?? { before: '', domain: texts().thisPage };
}

/** The title of the card, in which the name stands out. */
export function createTitle(question: PageQuestion & { topic: DialogTopic }): (Element | string)[] {
  const [before, after] = titleOf(question.topic);
  return [before, ...createName(subjectOf(question)), after];
}

/** The whole question as a sentence, for assistive technology. */
export function describeQuestion(question: PageQuestion): string {
  const { around, topic } = question;
  const all = texts();
  const name = fullName(subjectOf(question));
  if (isDialog(topic)) {
    const place = around ? ` ${all.embeddedIn(fullName(around))}` : '';
    return titleOf(topic).join(name) + place;
  }
  const parts = [name];
  if (around) parts.push(all.embeddedIn(fullName(around)));
  parts.push(
    `${all.wantsTo}: ${wishesOf(topic)
      .map(({ text }) => text)
      .join(', ')}`,
  );
  return parts.join(' ');
}
