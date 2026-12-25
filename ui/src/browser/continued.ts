/** What was completed for the text before, with the letters as the user types them, if it still fits. */
export function continued(completed: string | null, typed: string): string | null {
  if (completed === null || completed.length <= typed.length) return null;
  const isBegun = completed.toLowerCase().startsWith(typed.toLowerCase());
  return isBegun ? typed + completed.slice(typed.length) : null;
}
