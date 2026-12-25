import type { search as english } from './search-en.ts';

export const search: typeof english = {
  suggestions: 'Vorschläge',
  suggestionCount: (count) => (count === 1 ? '1 Vorschlag' : `${String(count)} Vorschläge`),
  searchWith: (engine) => `Mit ${engine} suchen`,
  openAddress: 'Adresse öffnen',
  switchToTab: 'Zum Tab wechseln',
  earlierSearch: 'Frühere Suche',

  search: 'Suche',
  searchEngine: 'Suchmaschine',
  searchEngineHint: 'Findet, was du in die Adressleiste tippst, wenn es keine Adresse ist',
  ownSearchEngine: 'Eigene Adresse …',
  searchAddress: 'Adresse der Suche',
  searchAddressHint:
    'Mit %s an der Stelle der Suchbegriffe. Solange nichts eingetragen ist, sucht Google.',
  searchAddressError: 'Gib eine Adresse wie https://search.example/?q=%s ein.',
  completedAddresses: 'Genutzte Websites ergänzen',
  completedAddressesHint:
    'Ergänzt beim Tippen den Rest der Adresse, sodass Enter die Website öffnet',
  searchSuggestions: 'Vorschläge der Suchmaschine',
  searchSuggestionsHint:
    'Schickt jeden Buchstaben, den du tippst, an die Suchmaschine. Tabs, Lesezeichen, besuchte Seiten und frühere Suchen werden auch ohne sie vorgeschlagen.',
};
