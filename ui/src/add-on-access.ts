import { texts } from './language.ts';
import type { AddOnAccess } from './protocol.ts';

export const NO_ACCESS: AddOnAccess = { permissions: [], other: [], allSites: false, sites: [] };

/** Says in one line what an add-on may do. */
export function describeAddOnAccess(access: AddOnAccess): string {
  const { access: words, addOnMayNothing } = texts();
  const actions = listActions(access);
  const websites = describeWebsites(access);
  if (actions.length === 0) return websites || addOnMayNothing;
  return [words.may(actions.join(' · ')), websites].filter(Boolean).join('. ');
}

export function listActions({ permissions, other }: AddOnAccess): string[] {
  const { access: words, addOnPermissions } = texts();
  return [
    ...permissions.map((permission) => addOnPermissions[permission]),
    ...other.map((name) => words.useOther(name)),
  ];
}

/** Names every website, because the user agrees to all of them. */
export function describeWebsites({ allSites, sites }: AddOnAccess): string {
  const { addOnWebsites, allWebsites } = texts();
  if (allSites) return addOnWebsites(allWebsites);
  return sites.length > 0 ? addOnWebsites(sites.join(', ')) : '';
}

/** What remains of an access without a part of it. */
export function withoutAccess(access: AddOnAccess, part: AddOnAccess): AddOnAccess {
  return {
    permissions: access.permissions.filter((name) => !part.permissions.includes(name)),
    other: access.other.filter((name) => !part.other.includes(name)),
    allSites: access.allSites && !part.allSites,
    sites: access.sites.filter((site) => !part.sites.includes(site)),
  };
}

export function isEmptyAccess({ permissions, other, allSites, sites }: AddOnAccess): boolean {
  return !allSites && permissions.length + other.length + sites.length === 0;
}
