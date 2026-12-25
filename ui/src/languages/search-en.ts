/** The texts for searches and for what the address bar suggests. */
export const search = {
  suggestions: 'Suggestions',
  suggestionCount: (count: number) =>
    count === 1 ? '1 suggestion' : `${String(count)} suggestions`,
  searchWith: (engine: string) => `Search with ${engine}`,
  openAddress: 'Open address',
  switchToTab: 'Switch to tab',
  earlierSearch: 'Earlier search',

  search: 'Search',
  searchEngine: 'Search engine',
  searchEngineHint: 'Finds what you type into the address bar when it is not an address',
  ownSearchEngine: 'Your own address…',
  searchAddress: 'Address of the search',
  searchAddressHint:
    'With %s where the search terms belong. Google searches as long as this is empty.',
  searchAddressError: 'Enter an address such as https://search.example/?q=%s.',
  completedAddresses: 'Complete websites you use',
  completedAddressesHint:
    'Adds the rest of the address while you type, so that Enter opens the website',
  searchSuggestions: 'Suggestions from the search engine',
  searchSuggestionsHint:
    'Sends every letter you type to the search engine. Tabs, bookmarks, visited pages and earlier searches are suggested without it.',
};
