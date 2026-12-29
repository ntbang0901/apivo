import { APP_NAME, COMMAND, MANIFEST, SCAN_LIST } from '@/brand/name';
import type { Language } from '@/engine/api';
import { translateEngine } from './engine';
import { vietnamese as shared } from './vi';

/** The English sentence is the key, so the code shows the text on screen. Values are Vietnamese. */
export type Dictionary = Record<string, string>;

/**
 * A placeholder, optionally with singular and plural forms. Double braces are how users write variables,
 * so those stay as they are and a variable name is filled in as `{{{name}}}`.
 */
export const PLACE = /(?:(?<!\{)|(?<=\{\{))\{(\w+)(?::([^|}]+)\|([^}]+))?\}/g;

/**
 * Two meanings spelled the same add a hint after this mark, such as `Run§noun`. The hint only picks the
 * translation and is never shown.
 */
const SENSE = '§';

/** Placeholders any sentence may use without the caller passing a value. */
const BRAND: Record<string, string> = {
  app: APP_NAME,
  cli: COMMAND,
  manifest: MANIFEST,
  scanList: SCAN_LIST,
};

const vietnamese: Dictionary = { ...shared };
let language: Exclude<Language, 'system'> = 'en';

export function setLanguage(next: Language): void {
  language = next === 'system' ? systemLanguage() : next;
  document.documentElement.lang = language;
}

/** The app has two languages, so a machine set to anything but Vietnamese reads English. */
const systemLanguage = () => (/^vi\b/i.test(navigator.language) ? 'vi' : 'en');

/** For text the engine has to write ahead of time, such as the request names in a template. */
export const currentLanguage = () => language;

/** Each feature brings its own Vietnamese. */
export function addVietnamese(entries: Dictionary): void {
  Object.assign(vietnamese, entries);
}

export const vietnameseOf = (text: string): string | undefined => vietnamese[text];

/**
 * Call only while rendering or inside a function, because the language can change while the app runs.
 *
 * Placeholders are written `{count}`. Write `{count:tab|tabs}` to pick the singular or the plural.
 */
export function t(text: string, values?: Record<string, string | number>): string {
  const translated = language === 'vi' ? vietnamese[text] : undefined;
  const found = translated ?? text.split(SENSE, 1).join('');
  return found.replace(PLACE, (whole, name: string, one?: string, many?: string) => {
    const value = values?.[name] ?? BRAND[name];
    if (value === undefined) return whole;
    if (one === undefined) return String(value);
    return Number(value) === 1 ? one : String(many);
  });
}

/** What `say` returns when the app is in language `one`. */
export function saidIn<T>(one: typeof language, say: () => T): T {
  const current = language;
  language = one;
  try {
    return say();
  } finally {
    language = current;
  }
}

/** Text already stored in data is in whatever language wrote it, so compare against every version. */
export const isSaying = (text: string, say: () => string): boolean =>
  text === saidIn('en', say) || text === saidIn('vi', say);

/**
 * The engine writes English. In Vietnamese a message it sends often is translated, and any other stays
 * as it is.
 */
export const fromEngine = (text: string): string =>
  language === 'vi' ? (translateEngine(text) ?? text) : text;

/**
 * The engine writes messages in lower case so they can follow other words. Standing alone they need a
 * capital, unless they open with something machine-made such as a path or a field name.
 */
export function sentence(text: string): string {
  const own = fromEngine(text);
  return /^\p{Ll}+[\s,]/u.test(own) ? own.charAt(0).toUpperCase() + own.slice(1) : own;
}

/** `least` fraction digits always show, for numbers that keep changing and must not make text jump. */
export function formatNumber(value: number, digits = 0, least = 0): string {
  const options = { maximumFractionDigits: digits, minimumFractionDigits: least };
  return new Intl.NumberFormat(language, options).format(value);
}

export function formatDate(at: number, options: Intl.DateTimeFormatOptions): string {
  return new Intl.DateTimeFormat(language, options).format(at);
}
