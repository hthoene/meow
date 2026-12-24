import type { errorPages as english } from './error-pages-en.ts';

const EXPOSED = 'Jemand könnte mitlesen oder ändern, was du hier siehst und eingibst.';

export const errorPages: typeof english = {
  tryAgain: 'Erneut versuchen',
  loadAgain: 'Neu laden',
  continueUntilRestart:
    'Wenn du fortfährst, warnt Meow dich bis zum nächsten Neustart nicht mehr vor dieser Website.',
  noException:
    'Diese Website erlaubt nur sichere Verbindungen. Sie lässt sich erst öffnen, wenn das behoben ist.',

  errors: {
    offline: {
      title: 'Keine Verbindung',
      reason:
        'Dieser Computer ist nicht mit dem Internet verbunden. Die Seite lädt von selbst, sobald die Verbindung wieder da ist.',
    },
    notFound: {
      title: 'Website nicht gefunden',
      reason: 'Unter dieser Adresse gibt es keine Website. Prüfe sie auf Tippfehler.',
    },
    noAnswer: {
      title: 'Keine Antwort',
      reason:
        'Die Website antwortet nicht. Vielleicht ist sie ausgefallen oder überlastet. Versuche es in ein paar Minuten erneut.',
    },
    proxy: {
      title: 'Keine Verbindung zum Proxy',
      reason:
        'Dieser Computer geht über einen Proxy ins Internet, der nicht antwortet. Prüfe die Netzwerkeinstellungen des Computers.',
    },
    encryption: {
      title: 'Keine sichere Verbindung',
      reason:
        'Die Website bietet keine Verschlüsselung an, die Meow für sicher hält. Ändern kann das nur ihr Betreiber.',
    },
    redirects: {
      title: 'Seite führt im Kreis',
      reason:
        'Die Website leitet immer wieder auf sich selbst weiter. Oft hilft es, ihre Cookies zu löschen.',
    },
    blocked: {
      title: 'Seite blockiert',
      reason:
        'Eine Erweiterung oder eine Funktion von Meow, zum Beispiel der Werbeblocker, lässt diese Seite nicht zu.',
    },
    noFile: {
      title: 'Datei nicht gefunden',
      reason: 'Vielleicht wurde sie verschoben, umbenannt oder gelöscht.',
    },
    resend: {
      title: 'Seite ist abgelaufen',
      reason:
        'Sie ist die Antwort auf etwas, das du eingegeben hast. Beim Neuladen wird das noch einmal gesendet, was zum Beispiel eine Bestellung wiederholen kann.',
    },
    unknown: {
      title: 'Seite nicht geladen',
      reason:
        'Auf dem Weg zu dieser Seite ist etwas schiefgegangen. Versuche es in ein paar Minuten erneut.',
    },
    unencrypted: {
      title: 'Verbindung nicht sicher',
      reason: `Diese Website bietet keine Verschlüsselung an. ${EXPOSED}`,
    },
    unencryptedForm: {
      title: 'Formular nicht sicher',
      reason: 'Die Website sendet deine Eingaben unverschlüsselt. Andere könnten sie mitlesen.',
    },
    crashed: {
      title: 'Diese Seite ist abgestürzt',
      reason:
        'Deine anderen Tabs laufen weiter. Was du auf dieser Seite eingegeben hast, ist vielleicht verloren.',
    },
    ended: {
      title: 'Seite beendet',
      reason:
        'Du hast eine Seite beendet, die nicht reagiert hat. Tabs derselben Website können mit ihr enden. Was du auf dieser Seite eingegeben hast, ist vielleicht verloren.',
    },
  },
  statusError: (status) => {
    if (status === 404 || status === 410)
      return {
        title: 'Seite nicht gefunden',
        reason:
          'Die Website hat unter dieser Adresse keine Seite. Vielleicht wurde sie verschoben oder gelöscht.',
      };
    if (status >= 500)
      return {
        title: 'Website hat ein Problem',
        reason:
          'Die Website antwortet, kann diese Seite aber nicht zeigen. Versuche es in ein paar Minuten erneut.',
      };
    return {
      title: 'Seite nicht verfügbar',
      reason:
        'Die Website lässt dich diese Seite nicht öffnen. Vielleicht musst du dich erst anmelden.',
    };
  },
  certificateError: {
    title: 'Verbindung nicht sicher',
    expired: (date) => `Das Zertifikat dieser Website ist am ${date} abgelaufen. ${EXPOSED}`,
    wrongTime:
      'Das Zertifikat dieser Website gilt zu dieser Zeit nicht. Prüfe, ob Datum und Uhrzeit dieses Computers stimmen.',
    otherWebsite: `Das Zertifikat gehört zu einer anderen Website. ${EXPOSED}`,
    unknownIssuer: `Für das Zertifikat dieser Website bürgt niemand, dem Meow vertraut. ${EXPOSED}`,
    revoked: `Das Zertifikat dieser Website wurde zurückgezogen. ${EXPOSED}`,
    unknown: `Das Zertifikat dieser Website ist nicht gültig. ${EXPOSED}`,
  },
};
