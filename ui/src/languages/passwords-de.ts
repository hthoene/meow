import type { passwords as english } from './passwords-en.ts';

export const passwords: typeof english = {
  protectedProfile: 'Mit Passwort geschützt',
  password: 'Passwort',
  passwordOf: (name) => `Passwort von ${name}`,
  currentPassword: 'Aktuelles Passwort',
  newPassword: 'Neues Passwort',
  repeatPassword: 'Passwort wiederholen',
  showPassword: 'Passwort anzeigen',
  hidePassword: 'Passwort verbergen',
  passwordLoss: 'Vergisst du das Passwort, ist das Profil verloren',
  passwordLossHint: 'Auch Meow kann es nicht wiederherstellen.',
  protectNew: 'Mit einem Passwort schützen',
  protectNewHint: 'Ohne das Passwort kann es niemand öffnen oder lesen.',
  protectTitle: (name) => `„${name}“ mit einem Passwort schützen`,
  protectDescription:
    'Alles im Profil wird verschlüsselt. Nur Name, Zeichen und Farbe bleiben sichtbar.',
  protectCloses: 'Seine Fenster schließen sich solange und kommen mit ihren Tabs wieder.',
  protectRestarts:
    'Meow muss dafür neu starten. Alle Fenster schließen sich und kommen mit ihren Tabs wieder, nur private Fenster nicht.',
  protectRemnants:
    'Spuren deiner jetzigen Daten können lesbar auf der Festplatte bleiben, besonders auf einer SSD. Bei einem neuen Profil mit Passwort gibt es sie von Anfang an nicht.',
  protect: 'Schützen',
  protectAndRestart: 'Schützen und neu starten',
  passwordTitle: (name) => `Passwort von „${name}“`,
  passwordAction: 'Was mit dem Passwort geschehen soll',
  changePassword: 'Passwort ändern',
  removePassword: 'Passwort entfernen',
  unprotectDescription:
    'Danach kann jeder, der diesen Computer benutzt, das Profil öffnen und seine Daten lesen.',
  passwordChanged: 'Das Passwort wurde geändert.',
  noPasswords: 'Profile können bisher nur unter Windows und Linux ein Passwort haben.',
  allProfiles: 'Alle Profile',
  deleteForGood:
    'Alle Daten sind dann endgültig weg. Niemand kann sie wiederherstellen, auch Meow nicht.',
  enterPassword: 'Gib ein Passwort ein.',
  passwordsDiffer: 'Die beiden Passwörter sind nicht gleich. Gib dieses noch einmal ein.',
  wrongPassword: 'Dieses Passwort ist falsch. Versuche es noch einmal.',
  passwordProblems: {
    notEnoughMemory: {
      title: 'Zu wenig freier Arbeitsspeicher',
      advice:
        'Das Prüfen eines Passworts braucht kurz 256 MB. Schließe andere Programme und versuche es noch einmal.',
    },
    damaged: {
      title: 'Das Profil ist beschädigt',
      advice: 'Es lässt sich nicht mehr öffnen. Du kannst es nur noch löschen.',
    },
    unsupported: {
      title: 'Auf diesem System nicht möglich',
      advice: 'Öffne das Profil mit Meow unter Windows oder Linux.',
    },
    unfinishedDownloads: {
      title: 'Es laufen noch Downloads',
      advice: 'Warte, bis sie fertig sind, oder brich sie ab. Versuche es dann noch einmal.',
    },
    failed: {
      title: 'Das hat nicht geklappt',
      advice: 'Prüfe, ob die Festplatte voll ist, und versuche es dann noch einmal.',
    },
  },
  conversions: {
    protect: {
      title: (name) => `„${name}“ bekommt sein Passwort`,
      step: 'Verschlüsseln',
      failure: 'Das Passwort wurde nicht gesetzt',
    },
    unprotect: {
      title: (name) => `Das Passwort von „${name}“ wird entfernt`,
      step: 'Entschlüsseln',
      failure: 'Das Passwort wurde nicht entfernt',
    },
  },
  conversionStarts: 'Vorbereiten',
  conversionHint: 'Bei einem großen Profil kann das einige Minuten dauern.',
  conversionUndone: 'Das Profil ist so, wie es vorher war.',
  hasPasswordNow: (name) => `„${name}“ hat jetzt sein Passwort`,
  readableRest: {
    title: 'Es gibt noch eine lesbare Kopie',
    advice:
      'Meow konnte alte Dateien nicht löschen und versucht es bei jedem Start erneut. Bleibt die Meldung, starte den Computer neu.',
  },
  displaced: {
    title: (name) => `„${name}“ lässt sich noch nicht öffnen`,
    problem: 'Meow kommt nicht an die Daten heran',
    stillProblem: 'Meow kommt immer noch nicht an die Daten heran',
    advice:
      'Es wurde nichts gelöscht. Vielleicht benutzt ein anderes Programm die Dateien, etwa ein Virenscanner oder eine Datensicherung. Schließe andere Programme und versuche es noch einmal, oder starte den Computer neu.',
  },
  tryAgain: 'Erneut versuchen',
};
