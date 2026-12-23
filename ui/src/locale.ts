/** English alone would mean the United States. */
const REGIONS: Record<string, string> = { en: 'en-GB' };

/** How to write dates in the language of the page, with the region of the system if it fits. */
export function dateLocale(): string {
  const language = document.documentElement.lang;
  const system = navigator.language;
  // Some systems name theirs in a way that no formatter understands.
  const isRegion = /^[a-z]+-[A-Z]{2}$/.test(system) && system.startsWith(language);
  return isRegion ? system : (REGIONS[language] ?? language);
}
