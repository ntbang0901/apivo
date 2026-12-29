export interface Link {
  from: number;
  to: number;
  /** The address with JSON or HTML escapes removed. */
  url: string;
}

const ADDRESS = /https?:(?:\\?\/){2}(?:\\\/|\\u[0-9a-fA-F]{4}|[^\s"'<>\\`|^{}])+/gi;
const CLOSERS: Record<string, string> = { ')': '(', ']': '[' };

/** The links in a stretch of text. `offset` is where the stretch starts in the whole body. */
export function linksIn(text: string, offset = 0, isMarkup = false): Link[] {
  return [...text.matchAll(ADDRESS)].flatMap((match) => {
    const shown = trimEnd(match[0]);
    const url = plain(shown, isMarkup);
    if (!/^https?:\/\/[^/?#]/i.test(url)) return [];
    const from = offset + match.index;
    return [{ from, to: from + shown.length, url }];
  });
}

/**
 * Punctuation right after a link belongs to the sentence, except a closing bracket whose opening one is
 * inside the link.
 */
function trimEnd(text: string): string {
  let end = text.length;
  for (; end > 0; end--) {
    const last = text[end - 1] ?? '';
    const opener = CLOSERS[last];
    const body = text.slice(0, end);
    const isStray = opener
      ? body.split(last).length > body.split(opener).length
      : /[.,;:!?*_~]/.test(last);
    if (!isStray) break;
  }
  return text.slice(0, end);
}

function plain(text: string, isMarkup: boolean): string {
  const unescaped = text
    .replace(/\\u([0-9a-f]{4})/gi, (_, code: string) =>
      String.fromCharCode(Number.parseInt(code, 16)),
    )
    .replace(/\\\//g, '/');
  return isMarkup ? unescaped.replace(/&amp;/g, '&') : unescaped;
}
