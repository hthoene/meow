import type { apps as english } from './apps-en.ts';

export const apps: typeof english = {
  installAsApp: 'Als App installieren',
  installQuestion: (name) => `${name} installieren?`,
  installAppHint:
    'Öffnet sich in einem eigenen Fenster und bekommt ein Symbol auf diesem Computer.',
  installApp: 'Installieren',
  openInMeow: 'In Meow öffnen',
  openApp: (name) => `${name} öffnen`,
  installedApps: 'Installierte Apps',
  installedAppsHint:
    'Websites mit eigenem Fenster und einem Symbol auf diesem Computer. Beim Entfernen bleiben ihre Anmeldungen erhalten.',
};
