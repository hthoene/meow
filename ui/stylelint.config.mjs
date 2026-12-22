const colourFunctions = /\b(?:rgba?|hsla?|hwb|(?:ok)?l(?:ab|ch)|color)\(\s*(?!\s|var\(|from\s)/i;
const themeOnlyUnits = ['px', 'rem', 'em'];

export default {
  extends: ['stylelint-config-standard'],
  ignoreFiles: ['dist/**', 'vendor/**'],
  reportNeedlessDisables: true,
  rules: {
    'color-no-hex': true,
    'color-named': 'never',
    'declaration-property-value-disallowed-list': { '/.*/': [colourFunctions] },
    'declaration-property-unit-disallowed-list': {
      '/^(?:margin|padding|gap|row-gap|column-gap|font-size|border-radius)/': themeOnlyUnits,
    },
    'selector-class-pattern': '^(?:s2g|meow)-[a-z0-9]+(?:[-_]{1,2}[a-z0-9]+)*$',
  },
  overrides: [
    {
      files: ['src/theme/**/*.css'],
      rules: {
        'color-no-hex': null,
        'declaration-property-value-disallowed-list': null,
      },
    },
  ],
};
