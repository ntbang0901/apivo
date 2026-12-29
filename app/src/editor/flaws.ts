import { formatNumber, t } from '@/i18n';

/** A spot in an input that will break the request, or that the eye cannot see. */
export interface Flaw {
  from: number;
  to: number;
  text: string;
  /** The whole field after fixing. `null` when what the user meant cannot be guessed. */
  fixed: string | null;
}

/** Takes no room on screen. The two joiners used by emoji and Persian are not here. */
export const INVISIBLE = '\\u00ad\\u200b\\u2060\\ufeff';
/** Looks exactly like an ordinary space. */
export const ODD_SPACE = '\\u00a0\\u1680\\u2000-\\u200a\\u202f\\u205f\\u3000';
const CONTROL = '\\u0000-\\u0008\\u000a-\\u001f\\u007f';

const all = (chars: string) => new RegExp(`[${chars}]`, 'g');

export function charName(char: string): string {
  const code = `U+${(char.codePointAt(0) ?? 0).toString(16).toUpperCase().padStart(4, '0')}`;
  if (char === ' ') return t('a space');
  if (char === '\n' || char === '\r') return t('a line break');
  if (all(INVISIBLE).test(char)) return t('an invisible character {code}', { code });
  if (all(ODD_SPACE).test(char)) return t('an unusual space {code}', { code });
  if (all(CONTROL).test(char)) return t('a control character {code}', { code });
  return `“${char}”`;
}

/** Removes invisible characters and turns special spaces and line breaks into ordinary spaces. */
const cleaned = (text: string) =>
  text
    .replace(/\s*[\r\n]+\s*/g, ' ')
    .replace(all(INVISIBLE + CONTROL), '')
    .replace(all(ODD_SPACE), ' ')
    .trim();

function find(text: string, wanted: RegExp): { at: number; char: string } | null {
  // Variable names are not sent, so what is inside `{{…}}` does not count.
  const outside = text.replace(/\{\{[^{}]*\}\}/g, (place) => 'x'.repeat(place.length));
  const at = outside.search(wanted);
  return at < 0 ? null : { at, char: String.fromCodePoint(text.codePointAt(at) ?? 0) };
}

function flawAt(
  { at, char }: { at: number; char: string },
  describe: (values: { what: string; at: string }) => string,
  fixed: string | null,
): Flaw {
  const text = describe({ what: charName(char), at: formatNumber(at + 1) });
  return { from: at, to: at + char.length, text, fixed };
}

/** Characters the eye cannot tell apart, usually slipped in by copying from a web page or a Word file. */
export function hiddenFlaw(value: string): Flaw | null {
  const found = find(value, all(INVISIBLE + ODD_SPACE + CONTROL));
  if (!found) return null;
  return flawAt(found, (values) => t('There is {what} at position {at}.', values), cleaned(value));
}

/** Everything outside the characters HTTP allows in a header name. */
const NOT_TOKEN = /[^!#$%&'*+\-.^_`|~\w]/u;

export function headerNameFlaw(name: string): Flaw | null {
  const start = name.length - name.trimStart().length;
  const found = find(name.trim(), NOT_TOKEN);
  if (!found) return null;
  const fixed = cleaned(name)
    .replace(/[\s:]+$/, '')
    .replace(/ +/g, '-');
  return flawAt(
    { ...found, at: start + found.at },
    (values) => t("A header name can't contain {what}, at position {at}.", values),
    // In a name with `{{variables}}` a fix could touch the variable name.
    fixed && !/[{}]/.test(name) && !NOT_TOKEN.test(fixed) ? fixed : null,
  );
}

/** Outside this range each server reads it differently, for example Vietnamese with stacked accents. */
const UNREADABLE = /[^\t\x20-\x7e\x80-\xff]/u;

export function headerValueFlaw(value: string): Flaw | null {
  const refused = find(value, /[\r\n\0]/);
  if (!refused) return hiddenFlaw(value) ?? unreadable(value);
  return flawAt(
    refused,
    (values) => t("The header value has {what} at position {at}, so it can't be sent.", values),
    cleaned(value),
  );
}

function unreadable(value: string): Flaw | null {
  const found = find(value, UNREADABLE);
  if (!found) return null;
  return flawAt(
    found,
    (values) =>
      t('The header value has {what} at position {at}, which many servers cannot read.', values),
    null,
  );
}

export function urlFlaw(url: string): Flaw | null {
  const [scheme] = /^\s*[a-z]+:\/\/\/*(?=[?#:])/i.exec(url) ?? [];
  if (scheme === undefined) return hiddenFlaw(url);
  const text = t('The URL is missing a host at position {at}.', { at: scheme.length + 1 });
  return { from: scheme.length, to: scheme.length + 1, text, fixed: null };
}
