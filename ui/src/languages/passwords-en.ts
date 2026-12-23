/** The texts about profiles with a password. */
export const passwords = {
  protectedProfile: 'Protected with a password',
  password: 'Password',
  passwordOf: (name: string) => `Password of ${name}`,
  currentPassword: 'Current password',
  newPassword: 'New password',
  repeatPassword: 'Repeat the password',
  showPassword: 'Show password',
  hidePassword: 'Hide password',
  passwordLoss: 'If you forget the password, the profile is lost',
  passwordLossHint: 'Nobody can restore it, not even Meow.',
  protectNew: 'Protect with a password',
  protectNewHint: 'Nobody can open or read the profile without it.',
  protectTitle: (name: string) => `Protect “${name}” with a password`,
  protectDescription:
    'Everything in the profile gets encrypted. Only its name, mark and colour stay visible.',
  protectCloses: 'Its windows close meanwhile and come back with their tabs.',
  protectRestarts:
    'Meow has to restart for this. All windows close and come back with their tabs, except private windows.',
  protectRemnants:
    'Traces of your current data can stay readable on the disk, especially on an SSD. A new profile with a password has none from the start.',
  protect: 'Protect',
  protectAndRestart: 'Protect and restart',
  passwordTitle: (name: string) => `Password of “${name}”`,
  passwordAction: 'What to do with the password',
  changePassword: 'Change password',
  removePassword: 'Remove password',
  unprotectDescription:
    'Afterwards, everyone who uses this computer can open the profile and read its data.',
  passwordChanged: 'The password was changed.',
  noPasswords: 'Profiles can only have a password on Windows and Linux so far.',
  allProfiles: 'All profiles',
  deleteForGood: 'All its data is gone for good. Nobody can restore it, not even Meow.',
  enterPassword: 'Enter a password.',
  passwordsDiffer: 'The two passwords are not the same. Enter this one again.',
  wrongPassword: 'This password is wrong. Try again.',
  passwordProblems: {
    notEnoughMemory: {
      title: 'Not enough free memory',
      advice: 'Checking a password needs 256 MB for a moment. Close other programs and try again.',
    },
    damaged: {
      title: 'The profile is damaged',
      advice: 'It cannot be opened any more. You can only delete it.',
    },
    unsupported: {
      title: 'Not possible on this system',
      advice: 'Open the profile with Meow on Windows or Linux.',
    },
    unfinishedDownloads: {
      title: 'Downloads are still running',
      advice: 'Let them finish or cancel them, then try again.',
    },
    failed: {
      title: 'That did not work',
      advice: 'Check whether the disk is full, then try again.',
    },
  },
  conversions: {
    protect: {
      title: (name: string) => `“${name}” gets its password`,
      step: 'Encrypting',
      failure: 'The password was not set',
    },
    unprotect: {
      title: (name: string) => `The password of “${name}” is removed`,
      step: 'Decrypting',
      failure: 'The password was not removed',
    },
  },
  conversionStarts: 'Preparing',
  conversionHint: 'This can take a few minutes if the profile is large.',
  conversionUndone: 'The profile is as it was before.',
  hasPasswordNow: (name: string) => `“${name}” has its password now`,
  readableRest: {
    title: 'A readable copy is still on the disk',
    advice:
      'Meow could not delete old files and tries again at every start. If this message stays, restart the computer.',
  },
  displaced: {
    title: (name: string) => `“${name}” cannot be opened yet`,
    problem: 'Meow cannot get to its data',
    stillProblem: 'Meow still cannot get to its data',
    advice:
      'Nothing was deleted. Another program may be using the files, such as a virus scanner or a backup. Close other programs and try again, or restart the computer.',
  },
  tryAgain: 'Try again',
};
