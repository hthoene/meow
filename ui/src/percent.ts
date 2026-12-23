/** Writes a percentage as the language of the page does. */
export function formatPercent(percent: number): string {
  const { lang } = document.documentElement;
  return new Intl.NumberFormat(lang, { style: 'percent' }).format(percent / 100);
}
