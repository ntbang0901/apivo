/**
 * Letters around the home row, leaving out those the Telex input method uses for tone marks or vowel
 * combinations (a, d, e, o, w, s, f, r, x, j, z), so no label gets typed as another letter.
 */
const LETTERS = [...'HKLNGTBVCPIYM'];

/** `count` labels, none a prefix of another, so typing one fully goes at once. Short labels first. */
export function makeLabels(count: number): string[] {
  let labels = [''];
  while (labels.length < count) {
    // Lengthening a label loses one and gains a whole alphabet, so lengthen only as needed, from the end.
    const [short = '', ...rest] = labels.toReversed().sort((a, b) => a.length - b.length);
    labels = [...rest, ...LETTERS.map((letter) => short + letter)];
  }
  return labels.toSorted((a, b) => a.length - b.length || order(a) - order(b)).slice(0, count);
}

const order = (label: string) =>
  [...label].reduce((sum, letter) => sum * LETTERS.length + LETTERS.indexOf(letter), 0);

/** The physical key of a letter, so labels can be typed with any input method and keyboard layout. */
export const letterOf = ({ code }: Pick<KeyboardEvent, 'code'>): string | null =>
  /^Key([A-Z])$/.exec(code)?.[1] ?? null;
