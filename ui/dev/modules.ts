import type { ModuleSetting, ModuleSettings, TimeUnitLimits } from '../src/protocol.ts';

export function createModules(): ModuleSettings[] {
  const setting = (
    key: string,
    title: string,
    control: ModuleSetting['control'],
    value: ModuleSetting['value'],
    section = '',
  ): ModuleSetting => {
    const description = `What “${title}” changes`;
    return { key, title, description, section, needs: null, control, value, default: value };
  };
  const TIME_UNITS: TimeUnitLimits[] = [
    { unit: 'm', min: 10, max: 86400 },
    { unit: 'h', min: 1, max: 1440 },
    { unit: 'd', min: 1, max: 60 },
  ];
  const options = ['Small', 'Medium', 'Large'].map((title) => ({ value: title, title }));
  return [
    {
      id: 'sample',
      name: 'Sample module',
      description: 'Shows every kind of setting.',
      area: 'own',
      settings: [
        setting('enabled', 'Enabled', { type: 'toggle' }, true),
        setting('size', 'Size', { type: 'choice', options }, 'Medium'),
        setting('color', 'Colour', { type: 'color' }, '#4a90d9'),
        setting('name', 'Name', { type: 'text' }, 'Meow'),
        setting('hours', 'Hours', { type: 'integer', min: 1, max: 720 }, 24, 'Details'),
        setting('time', 'Time', { type: 'timeSpan', units: TIME_UNITS }, '1d', 'Details'),
        setting('websites', 'Websites', { type: 'list' }, [], 'Details'),
      ],
      buttons: [{ command: 'press', title: 'Sample button', shown: true, default: true }],
    },
  ];
}
