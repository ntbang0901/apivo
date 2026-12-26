export interface Link {
  from: number;
  to: number;
  /** Địa chỉ đã bỏ các dấu thoát của JSON hay HTML. */
  url: string;
}

const ADDRESS = /https?:(?:\\?\/){2}(?:\\\/|\\u[0-9a-fA-F]{4}|[^\s"'<>\\`|^{}])+/gi;
const CLOSERS: Record<string, string> = { ')': '(', ']': '[' };

/** Các đường link trong một đoạn chữ. `offset` là chỗ đoạn này bắt đầu trong cả body. */
export function linksIn(text: string, offset = 0, isMarkup = false): Link[] {
  return [...text.matchAll(ADDRESS)].flatMap((match) => {
    const shown = trimEnd(match[0]);
    const url = plain(shown, isMarkup);
    if (!/^https?:\/\/[^/?#]/i.test(url)) return [];
    const from = offset + match.index;
    return [{ from, to: from + shown.length, url }];
  });
}

/** Dấu câu đứng ngay sau link là của câu văn, trừ dấu đóng ngoặc có dấu mở nằm trong link. */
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
