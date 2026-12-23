import type { PageQuestion, Permission, QuestionTopic, WebsiteName } from '../src/protocol.ts';

/**
 * Reads options such as `?ask=camera,microphone&asker=www.|railguide.example&around=www.|harbour.example`.
 * `program=Mail` asks about a link instead, and `program=` is one that no program opens.
 */
export function createQuestion(options: URLSearchParams): PageQuestion | null {
  const topic = createTopic(options);
  if (!topic) return null;
  const website = createName(options.get('asker') ?? 'www.|railguide.example');
  const around = options.get('around');
  return { id: 1, website, around: around === null ? null : createName(around), topic };
}

function createTopic(options: URLSearchParams): QuestionTopic | null {
  const program = options.get('program');
  if (program !== null) {
    const address = options.get('link') ?? 'mailto:tickets@railguide.example?subject=Question';
    return { type: 'program', program: program || null, address };
  }
  const permissions = options.get('ask')?.split(',') as Permission[] | undefined;
  return permissions
    ? { type: 'permissions', permissions, canRemember: !options.has('private') }
    : null;
}

function createName(name: string): WebsiteName {
  const [before = '', domain = ''] = name.split('|');
  return { before, domain };
}
