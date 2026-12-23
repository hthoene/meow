export const mainMenu = {
  menu: 'Menu',
  newWindow: 'New window',
  newGuestWindow: 'New guest window',
  zoom: 'Zoom',
  zoomIn: 'Zoom in',
  zoomOut: 'Zoom out',
  zoomSign: (percent: string): string => `Zoom: ${percent}`,
  resetZoom: 'Reset',
  fullScreen: 'Full screen',
  findOnPage: 'Find on page',
  print: 'Print',
  /** As they stand on the keyboard. */
  keys: { control: 'Ctrl', shift: 'Shift', delete: 'Del' },
};
