import type { DynamicVariable, VariableFunction, VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import { originOf } from '@/state/variables';
import { lastPipe } from './expression';
import { aboutFunction } from './functionNames';
import { endOfPlace, shownValue, typingName } from './template';

/** A row in the suggestion list, and where it will go. */
export interface Suggestion {
  label: string;
  detail?: string;
  /** Where the variable is kept, shown at the end of the row. */
  origin?: string;
  from: number;
  to: number;
  text: string;
  /** The part of `text` selected after inserting, so the user types over it. */
  select?: [from: number, to: number];
  /** A dialog has to be used before knowing what to insert. */
  picker?: 'response';
}

interface Sources {
  variables: VisibleVariable[];
  dynamic: DynamicVariable[];
  functions?: VariableFunction[];
  suggestions?: readonly string[] | undefined;
}

const MOST = 60;
type End = ReturnType<typeof endOfPlace>;

export function suggestionsAt(value: string, caret: number, sources: Sources): Suggestion[] {
  const typing = typingName(value, caret);
  if (typing) {
    const end = endOfPlace(value, caret);
    const pipe = sources.functions?.length ? lastPipe(typing.name) : -1;
    // A prompt uses the pipe for choices; it is a function only after a space.
    const isFunction = pipe >= 0 && (!/^\s*\?/.test(typing.name) || typing.name[pipe - 1] === ' ');
    return isFunction
      ? functionsFor(typing.from + 2 + pipe + 1, typing.name.slice(pipe + 1), end, sources)
      : variablesFor(typing, end, sources);
  }
  const wanted = value.trim().toLowerCase();
  if (!sources.suggestions || !wanted || caret !== value.length) return [];
  return sources.suggestions
    .filter((text) => text.toLowerCase().includes(wanted) && text.toLowerCase() !== wanted)
    .toSorted((a, b) => rank(a, wanted) - rank(b, wanted))
    .slice(0, MOST)
    .map((text) => ({ label: text, from: 0, to: value.length, text }));
}

function functionsFor(
  from: number,
  typed: string,
  { to, isPiped }: End,
  { functions = [] }: Sources,
): Suggestion[] {
  const wanted = typed.trim().toLowerCase();
  return functions
    .filter(({ name }) => name.toLowerCase().includes(wanted))
    .toSorted((a, b) => rank(a.name, wanted) - rank(b.name, wanted))
    .map((one) => {
      const { name, args } = one;
      // An optional part ends with `?`.
      const needed = args
        .split(', ')
        .filter((one) => one && !one.endsWith('?'))
        .join(', ');
      const call = ` ${name}${needed && `(${needed})`}`;
      const start = call.length - needed.length - 1;
      return {
        label: args ? `${name}(${args})` : name,
        detail: aboutFunction(one),
        from,
        to,
        text: isPiped ? call : `${call}}}`,
        ...(needed ? { select: [start, start + needed.length] as [number, number] } : {}),
      };
    });
}

/** Ways of getting a value without declaring a variable. */
const sourcesOf = (): Omit<Suggestion, 'from' | 'to'>[] => {
  const asked = t('OTP code');
  return [
    {
      label: `?${asked}`,
      detail: t('Ask for the value right before sending'),
      text: `{{?${asked}}}`,
      select: [3, 3 + asked.length],
    },
    {
      label: '$response(…)',
      detail: t("Take from another request's response"),
      text: '',
      picker: 'response',
    },
    {
      label: '$file(…)',
      detail: t('Read a file'),
      text: "{{$file('./')}}",
      select: [11, 11],
    },
  ];
};

function variablesFor(
  { from, name }: { from: number; name: string },
  { to, isPiped }: End,
  { variables, dynamic, functions }: Sources,
): Suggestion[] {
  const wanted = name.trim().toLowerCase();
  const known = variables
    .filter(({ shadowed }) => !shadowed)
    .map((variable) => ({
      label: variable.name,
      detail: shownValue(variable),
      origin: originOf(variable),
    }));
  const built = dynamic.map(({ name, about }) => ({ label: name, detail: about }));
  const named = [...known, ...built]
    .filter(({ label }) => label.toLowerCase().includes(wanted))
    .toSorted((a, b) => rank(a.label, wanted) - rank(b.label, wanted))
    .slice(0, MOST)
    .map((option) => ({ ...option, text: `{{${option.label}${isPiped ? '' : '}}'}` }));
  // These are complete expressions and cannot go inside another.
  const others =
    functions?.length && !isPiped
      ? sourcesOf().filter(({ label }) => label.toLowerCase().startsWith(wanted))
      : [];
  return [...named, ...others].map((option) => ({ ...option, from, to }));
}

/** Names starting with the typed text come first; the rest keep their order. */
const rank = (label: string, wanted: string) => (label.toLowerCase().startsWith(wanted) ? 0 : 1);
