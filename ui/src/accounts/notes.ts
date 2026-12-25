import { texts } from '../language.ts';
import type { Account, AccountMenu } from '../protocol.ts';

/** What the user should know before they choose the account. The first one has no limits. */
export function notesOf(
  { accounts, second, switching, incomplete }: AccountMenu,
  account: Account,
): string[] {
  const all = texts();
  if (account.id === switching) return [all.opensAccount];
  if (account.id === accounts[0]?.id) return [];
  const replaced = accounts.find(({ id }) => id === second && id !== account.id);
  const notes = [replaced ? all.replacesAccount(replaced.name) : all.noNotifications];
  if (incomplete.includes(account.id)) notes.push(all.mayNeedSignIn);
  return notes;
}

/** The first number that no account has as its name. */
export function suggestName(accounts: readonly Account[], from = accounts.length + 1): string {
  const name = texts().accountNumber(from);
  return accounts.some((account) => account.name === name) ? suggestName(accounts, from + 1) : name;
}
