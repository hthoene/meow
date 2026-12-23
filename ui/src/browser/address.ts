import type { WebsiteName } from '../protocol.ts';

export interface AddressParts {
  before: string;
  host: string;
  after: string;
}

/** Splits an address so that the domain can be emphasised, which tells whose website it is. */
export function splitAddress(address: string, website: WebsiteName | null): AddressParts {
  if (!website || !isWebsite(address) || !URL.canParse(address))
    return { before: '', host: address.replace(/^(meow:.*?)\/(\?.*)?$/, '$1'), after: '' };
  const { pathname, search, hash } = new URL(address);
  const path = pathname === '/' && !search && !hash ? '' : pathname;
  return { before: website.before, host: website.domain, after: path + search + hash };
}

export function isWebsite(address: string): boolean {
  return /^https?:/.test(address);
}
