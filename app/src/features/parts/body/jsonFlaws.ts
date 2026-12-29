import { type Action, type Diagnostic, linter } from '@codemirror/lint';
import type { Text } from '@codemirror/state';
import type { EditorView } from '@codemirror/view';
import { charName, INVISIBLE, ODD_SPACE } from '@/editor/flaws';
import { check, isUnfinished, straight, type Why, type Wrong } from '@/editor/json/check';
import { t } from '@/i18n';

interface Flaw {
  from: number;
  to: number;
  kind: 'quote' | 'comma' | 'space';
  insert: string;
}

/**
 * Strings, comments and `{{variables}}` are skipped; nothing inside them is broken. A curly single quote is
 * also the English apostrophe, so a closing one must come before a JSON sign.
 */
const TOKEN = new RegExp(
  [
    '"(?:[^"\\\\\\n]|\\\\.)*"?',
    '//[^\\n]*',
    '/\\*[\\s\\S]*?\\*/',
    '\\{\\{[^{}"\\n]*\\}\\}',
    '[“”„‟]([^“”„‟\\n]*)[“”„‟]?',
    '[‘’‚‛]([^\\n]{0,2000}?)[‘’‛](?=\\s*(?:[:,}\\]]|$))',
    `([${INVISIBLE}${ODD_SPACE}]+)`,
    ',',
  ].join('|'),
  'g',
);
const CLOSING = /^(?:\s|\/\/[^\n]*|\/\*[\s\S]*?\*\/)*[}\]]/;

/** Common mistakes when copying JSON from chat, web pages or code. */
export function findFlaws(text: string): Flaw[] {
  const flaws: Flaw[] = [];
  for (const match of text.matchAll(TOKEN)) {
    const { 0: token, 1: inDouble, 2: inSingle, 3: space, index: from } = match;
    const to = from + token.length;
    const inside = inDouble ?? inSingle;
    if (inside !== undefined) {
      const isClosed = token.length > inside.length + 1;
      const insert = isClosed ? straight(inside) : `"${inside}`;
      flaws.push({ from, to, kind: 'quote', insert });
    } else if (space !== undefined) {
      const insert = new RegExp(`[${ODD_SPACE}]`).test(space) ? ' ' : '';
      flaws.push({ from, to, kind: 'space', insert });
    } else if (token === ',' && CLOSING.test(text.slice(to, to + LOOK_AHEAD))) {
      flaws.push({ from, to, kind: 'comma', insert: '' });
    }
  }
  return flaws;
}

const LOOK_AHEAD = 2000;
/**
 * Bodies larger than this are usually machine generated, and checking on every keystroke only slows things.
 */
const MOST = 2_000_000;
/** Pasting a large wrong file, marking the first few hundred places is enough. */
const MOST_MARKS = 300;

const known = new WeakMap<Text, Flaw[]>();

/** Merely moving the cursor does not require rechecking the body. */
export function flawsIn(doc: Text): Flaw[] {
  const old = known.get(doc);
  if (old) return old;
  const flaws = doc.length > MOST ? [] : findFlaws(doc.toString());
  known.set(doc, flaws);
  return flaws;
}

const checked = new WeakMap<Text, Wrong | null>();

/**
 * The first syntax error once no pasting mistakes remain. `null` while the cursor is still where you are
 * typing.
 */
export function wrongIn({ state, hasFocus }: EditorView): Wrong | null {
  const { doc } = state;
  if (doc.length > MOST || flawsIn(doc).length) return null;
  let wrong = checked.get(doc);
  if (wrong === undefined) {
    wrong = check(doc.toString());
    checked.set(doc, wrong);
  }
  const typing =
    wrong && hasFocus && isUnfinished(doc.toString(), state.selection.main.head, wrong);
  return typing ? null : wrong;
}

const WHY: Record<Why, (what: string) => string> = {
  unclosed: (what) => t('Missing the closing bracket for {what}', { what }),
  string: () => t('The text is missing its closing quote'),
  quote: () => t('JSON only accepts straight double quotes'),
  key: () => t('Field names need double quotes'),
  word: (what) => t('{what} is not a JSON value', { what }),
  value: () => t('A value is missing'),
  name: () => t('A field name is missing'),
  colon: () => t('A colon is missing'),
  comma: () => t('A comma is missing'),
  extra: () => t('Extra comma'),
  wrong: (what) => t('Expected {what}', { what }),
  escape: (what) =>
    what === '\t'
      ? t('A tab inside a JSON string must be written as {code}', { code: '\\t' })
      : t('A backslash inside a JSON string must be doubled'),
  after: () => t('Extra text after the JSON'),
};

export const whyWrong = ({ why, what = '' }: Wrong): string => WHY[why](what);

/** Fixes everything at once, so undo is one step too. */
export function fixAll(view: EditorView): void {
  view.dispatch({ changes: flawsIn(view.state.doc), userEvent: 'input.fix' });
}

function wordsFor(kind: Flaw['kind'], text: string): { message: string; fix: string } {
  switch (kind) {
    case 'quote':
      return {
        message: t('JSON only accepts straight double quotes, these are curly.'),
        fix: t('Change to straight quotes'),
      };
    case 'comma':
      return {
        message: t('Extra comma, a closing bracket comes right after it.'),
        fix: t('Remove this comma'),
      };
    case 'space':
      return {
        message: t("JSON doesn't accept {what}.", { what: charName(text) }),
        fix: t('Fix it'),
      };
  }
}

export const whyFlawed = ({ kind }: Flaw, text: string): string => wordsFor(kind, text).message;

function diagnose(view: EditorView): Diagnostic[] {
  const { state } = view;
  const flaws = flawsIn(state.doc);
  const wrong = wrongIn(view);
  if (wrong) return [structural(wrong)];
  const all: Action = { name: t('Fix all {count}', { count: flaws.length }), apply: fixAll };
  return flaws.slice(0, MOST_MARKS).map(({ from, to, kind, insert }) => {
    const { message, fix: name } = wordsFor(kind, state.sliceDoc(from, from + 1));
    const fix: Action = {
      name,
      apply: (view, start, end) =>
        view.dispatch({ changes: { from: start, to: end, insert }, userEvent: 'input.fix' }),
    };
    return { from, to, severity: 'error', message, actions: flaws.length > 1 ? [fix, all] : [fix] };
  });
}

function structural(wrong: Wrong): Diagnostic {
  const { from, to, fix } = wrong;
  const actions: Action[] = fix
    ? [
        {
          name: t('Fix it'),
          apply: (view) => view.dispatch({ changes: fix, userEvent: 'input.fix' }),
        },
      ]
    : [];
  // An error at the end of the text has nothing to underline, so underline the character before.
  const at = to > from ? from : Math.max(0, from - 1);
  return { from: at, to: Math.max(to, from), severity: 'error', message: whyWrong(wrong), actions };
}

export const jsonLint = linter(diagnose, {
  delay: 400,
  // Only reports after leaving the place being typed, so cursor moves need rechecking.
  needsRefresh: (update) => update.selectionSet || update.focusChanged,
});
