import { call } from '@/engine/client';
import { t } from '@/i18n';
import { prettyGraphql } from './graphql';
import { layoutChanges } from './layout';

export type FormatKind = 'json' | 'xml' | 'html' | 'javascript' | 'graphql';

/** Reformats the whole stretch. Throws with line and column on a syntax error. */
export async function pretty(text: string, kind: FormatKind, indent: string): Promise<string> {
  if (kind === 'graphql') return prettyGraphql(text, indent);
  if (kind === 'json' || kind === 'xml') return call('text.format', { text, kind, indent });
  const beautify = (await import('js-beautify')).default;
  const isTab = indent === '\t';
  const options = {
    indent_size: isTab ? 1 : indent.length,
    indent_char: isTab ? '\t' : ' ',
    end_with_newline: text.endsWith('\n'),
    max_preserve_newlines: 2,
  };
  const next =
    kind === 'html'
      ? beautify.html(text, options)
      : beautify.js_beautify(text, {
          ...options,
          // The library's types do not list this combined form, although its documentation does.
          brace_style: 'collapse,preserve-inline' as 'preserve-inline',
        });
  if (!layoutChanges(text, next)) {
    throw new Error(t('Formatting this would change its content, so the text was kept as it is'));
  }
  return next;
}

/**
 * Reformats a stretch in the middle of a document. A few adjacent lines of a JSON object or array are not
 * complete JSON, so they are wrapped in brackets and unwrapped again.
 */
export async function prettyPart(text: string, kind: FormatKind, indent: string): Promise<string> {
  // Fields selected from the middle of a query also go one per line, as when inside braces.
  if (kind === 'graphql' && !/^(\{|(query|mutation|subscription|fragment)\b)/.test(text)) {
    return inside(await pretty(`{${text}}`, kind, indent), indent);
  }
  try {
    return await pretty(text, kind, indent);
  } catch (error) {
    if (kind !== 'json') throw error;
    const [items = '', comma = ''] = /^([\s\S]*?)(,?)$/.exec(text)?.slice(1) ?? [];
    for (const [open, close] of ['{}', '[]'] as const) {
      const whole = await pretty(`${open}${items}${close}`, kind, indent).catch(() => null);
      if (whole !== null) return inside(whole, indent) + comma;
    }
    throw error;
  }
}

/** What sits between the added brackets, outdented one level. */
const inside = (whole: string, indent: string): string =>
  whole
    .split('\n')
    .slice(1, -1)
    .map((line) => line.slice(indent.length))
    .join('\n');
