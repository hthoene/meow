const SITE = /^[a-z\d_-]+(\.[a-z\d_-]+)*$/;

/** The host a person means by an address or a part of it, or `null` if there is none. */
export function parseSite(input: string): string | null {
  const text = input.trim().replace(/^\*\./, '');
  const address = text.includes('://') ? text : `https://${text}`;
  if (!URL.canParse(address)) return null;
  // An exception includes the subdomains, so the one most people leave out goes.
  const host = new URL(address).hostname.replace(/^www\.(?=.+\.)/, '').replace(/\.$/, '');
  return SITE.test(host) ? host : null;
}

/** Whether the address belongs to a website and has `%s` behind it, in the place of the search terms. */
export function isSearchAddress(address: string): boolean {
  return /^https?:\/\/[^/?#\s%]+[/?#]\S*$/.test(address) && address.includes('%s');
}

/** Whether the browser can use the address as a DNS server. */
export function isDnsServer(address: string): boolean {
  return !/\s/.test(address) && URL.canParse(address) && address.startsWith('https://');
}
