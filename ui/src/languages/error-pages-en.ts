const EXPOSED = 'Someone could read or change what you see and enter here.';

export const errorPages = {
  tryAgain: 'Try again',
  loadAgain: 'Load again',
  continueUntilRestart:
    'If you continue, Meow does not warn you about this website again until you restart it.',
  noException:
    'This website only allows secure connections, so it cannot be opened until that is fixed.',

  errors: {
    offline: {
      title: 'No connection',
      reason:
        'This computer is not connected to the internet. The page loads by itself as soon as the connection is back.',
    },
    notFound: {
      title: 'Website not found',
      reason: 'There is no website at this address. Check it for typing mistakes.',
    },
    noAnswer: {
      title: 'No answer',
      reason:
        'The website does not respond. It may be down or overloaded. Try again in a few minutes.',
    },
    proxy: {
      title: 'No connection to the proxy',
      reason:
        'This computer connects to the internet through a proxy, which does not respond. Check the network settings of the computer.',
    },
    encryption: {
      title: 'No secure connection',
      reason:
        'The website offers no encryption that Meow considers safe. Only its operator can change that.',
    },
    redirects: {
      title: 'Page leads in circles',
      reason: 'The website keeps forwarding to itself. Clearing its cookies often helps.',
    },
    blocked: {
      title: 'Page blocked',
      reason:
        'An extension or a feature of Meow, such as ad blocking, does not let this page open.',
    },
    noFile: {
      title: 'File not found',
      reason: 'It may have been moved, renamed or deleted.',
    },
    resend: {
      title: 'Page has expired',
      reason:
        'It is the answer to something you entered. Loading it again sends that again, which could for example repeat an order.',
    },
    unknown: {
      title: 'Page did not load',
      reason: 'Something went wrong on the way to this page. Try again in a few minutes.',
    },
    unencrypted: {
      title: 'Connection not secure',
      reason: `This website offers no encryption. ${EXPOSED}`,
    },
    unencryptedForm: {
      title: 'Form not secure',
      reason: 'The website sends what you entered without encryption. Others could read it.',
    },
    crashed: {
      title: 'This page crashed',
      reason: 'Your other tabs keep running. What you typed on this page may be lost.',
    },
    ended: {
      title: 'Page ended',
      reason:
        'You ended a page that did not respond. Tabs of the same website can end with it. What you typed on this page may be lost.',
    },
  },
  statusError: (status: number) => {
    if (status === 404 || status === 410)
      return {
        title: 'Page not found',
        reason: 'The website has no page at this address. It may have been moved or deleted.',
      };
    if (status >= 500)
      return {
        title: 'Website has a problem',
        reason: 'The website responds, but cannot show this page. Try again in a few minutes.',
      };
    return {
      title: 'Page not available',
      reason: 'The website does not let you open this page. You may have to sign in first.',
    };
  },
  certificateError: {
    title: 'Connection not secure',
    expired: (date: string) => `The certificate of this website expired on ${date}. ${EXPOSED}`,
    wrongTime:
      'The certificate of this website is not valid at this time. Check whether the date and time of this computer are right.',
    otherWebsite: `The certificate belongs to another website. ${EXPOSED}`,
    unknownIssuer: `Nobody that Meow trusts vouches for the certificate of this website. ${EXPOSED}`,
    revoked: `The certificate of this website was withdrawn. ${EXPOSED}`,
    unknown: `The certificate of this website is not valid. ${EXPOSED}`,
  },
};
