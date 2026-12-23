export const mainMenu = {
  menu: 'Menu',
  newWindow: 'New window',
  newGuestWindow: 'New guest window',
  history: 'History',
  zoom: 'Zoom',
  zoomIn: 'Zoom in',
  zoomOut: 'Zoom out',
  zoomSign: (percent: string): string => `Zoom: ${percent}`,
  resetZoom: 'Reset',
  fullScreen: 'Full screen',
  findOnPage: 'Find on page',
  print: 'Print',
  clearBrowsingData: 'Clear browsing data',
  /** As they stand on the keyboard. */
  keys: { control: 'Ctrl', shift: 'Shift', delete: 'Del' },
};
