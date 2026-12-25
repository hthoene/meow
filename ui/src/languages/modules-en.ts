export const modules = {
  buttonInToolbar: 'Button in the toolbar',
  resetSettings: 'Reset settings',
  undoReset: 'Undo reset',
  oneEntryPerLine: 'One per line',
  chooseColor: (setting: string) => `Choose colour for ${setting}`,
  decrease: (setting: string) => `Decrease ${setting}`,
  increase: (setting: string) => `Increase ${setting}`,
  timeUnits: {
    m: (count: number): string => (count === 1 ? 'Minute' : 'Minutes'),
    h: (count: number): string => (count === 1 ? 'Hour' : 'Hours'),
    d: (count: number): string => (count === 1 ? 'Day' : 'Days'),
  },
  unitOf: (setting: string) => `Unit for ${setting}`,
};
