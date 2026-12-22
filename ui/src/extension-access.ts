import { texts } from './language.ts';
import type { ExtensionAccess } from './protocol.ts';

const SHOWN_SITES = 5;

/** Says in one line what an extension may read and change. */
export function describeAccess({ allSites, sites, permissions, other }: ExtensionAccess): string {
  const {
    may,
    mayNothing,
    changeAllSites,
    changeSites,
    moreSites,
    extensionPermissions,
    useOther,
  } = texts().access;
  const names = sites.map((site) => site.replace('*.', ''));
  const shown = [...new Set(names)];
  const hidden = shown.splice(SHOWN_SITES).length;
  if (hidden > 0) shown.push(moreSites(hidden));
  const parts = [
    ...(allSites ? [changeAllSites] : []),
    ...(shown.length > 0 ? [changeSites(shown.join(', '))] : []),
    ...permissions.map((permission) => extensionPermissions[permission]),
    ...(other.length > 0 ? [useOther(other.join(', '))] : []),
  ];
  return parts.length > 0 ? may(parts.join(' · ')) : mayNothing;
}
