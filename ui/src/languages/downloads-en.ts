export const downloads = {
  downloads: 'Downloads',
  downloadButton: (loading: number, isWaiting: boolean) => {
    if (isWaiting) return 'Downloads: a file needs your decision';
    return loading > 0 ? `Downloads: ${String(loading)} in progress` : 'Downloads';
  },
  noDownloads: 'No downloads yet',
  clearDownloads: 'Clear list',
  ofTotal: (received: string, total: string) => `${received} of ${total}`,
  timeLeft: (time: string) => `${time} left`,
  downloadStates: {
    paused: 'Paused',
    missing: 'Moved or deleted',
    cancelled: 'Cancelled',
  },
  downloadDangers: {
    fileType: 'Files of this type can harm your computer. Keep it only if you trust its source.',
    harmful: 'This file is probably dangerous. Delete it unless you know exactly what it is.',
    insecure: 'It came over an insecure connection, so others could have changed it.',
  },
  downloadFailures: {
    network: 'Failed: connection lost',
    website: 'Failed: the website does not provide the file',
    diskFull: 'Failed: not enough space',
    disk: 'Failed: the file cannot be saved in this folder',
    blocked: 'Failed: blocked for your security',
    unknown: 'Failed',
  },
  downloadActions: {
    pause: 'Pause',
    resume: 'Resume',
    cancel: 'Cancel',
    retry: 'Try again',
    reveal: 'Show in folder',
    remove: 'Remove from list',
    keep: 'Keep',
    discard: 'Delete',
  },
  keepDownloading: 'Keep downloading',
  downloadQuestions: {
    cancelDownloadsAndClose: {
      title: 'Close and cancel downloads?',
      loss: describeLoss,
      confirm: 'Close anyway',
    },
    cancelDownloadsAndRestart: {
      title: 'Restart and cancel downloads?',
      loss: describeLoss,
      confirm: 'Restart anyway',
    },
  },
  downloadFolder: 'Folder',
  systemFolder: 'Use default',
  change: 'Change',
  askDownloadPlace: 'Ask where to save each file',
  askDownloadPlaceHint: 'Otherwise files go straight to the folder.',
  downloadButtonShown: 'Button in the toolbar',
  downloadButtonShownHint:
    'Automatic shows it as soon as there is a download. The list also opens with Ctrl + J, or Cmd + J on a Mac. It is empty again after a restart.',
};

function describeLoss(unfinished: number): string {
  return `${String(unfinished)} ${unfinished === 1 ? 'download is' : 'downloads are'} not finished and will be lost.`;
}
