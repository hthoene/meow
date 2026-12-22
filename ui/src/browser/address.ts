export interface AddressParts {
  before: string;
  host: string;
  after: string;
}

/** Splits an address so that the part identifying the site can be emphasised. */
export function splitAddress(address: string): AddressParts {
  const url = URL.canParse(address) ? new URL(address) : null;
  if (!url?.host || !/^https?:$/.test(url.protocol))
    return { before: '', host: address.replace(/^(meow:.*?)\/(\?.*)?$/, '$1'), after: '' };
  const prefix = url.host.startsWith('www.') ? 'www.' : '';
  const path = url.pathname === '/' && !url.search && !url.hash ? '' : url.pathname;
  return {
    before: prefix,
    host: url.host.slice(prefix.length),
    after: path + url.search + url.hash,
  };
}

/** Whether the page came over a connection that others can read and change. */
export function isInsecure(address: string): boolean {
  return address.startsWith('http://');
}
