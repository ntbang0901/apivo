import { clike } from '@codemirror/legacy-modes/mode/clike';

const words = (text: string) => Object.fromEntries(text.split(' ').map((word) => [word, true]));

/** Enough to read a standalone piece of PHP with no HTML mixed in. */
export const php = clike({
  name: 'php',
  keywords: words(
    'as break case catch class const continue declare default do echo else elseif extends final finally fn for foreach function global if implements include include_once instanceof interface match namespace new print private protected public readonly require require_once return static switch throw trait try use while yield',
  ),
  blockKeywords: words('catch class do else elseif finally for foreach if switch try while'),
  atoms: words('true false null TRUE FALSE NULL'),
  multiLineStrings: true,
});
