export interface DocValue {
  type: string;
  about: string;
}

export interface DocComment {
  about: string;
  params: (DocValue & { name: string })[];
  returns: DocValue | null;
  deprecated: string | null;
  examples: string[];
}

/** `null` khi đó không phải chú thích tài liệu `/** … *\/`. */
export function readComment(comment: string): DocComment | null {
  if (!comment.startsWith('/**')) return null;
  const lines = comment
    .slice(3, -2)
    .split('\n')
    .map((line) => line.replace(/^\s*\* ?/, ''));
  const about: string[] = [];
  const tags: { tag: string; lines: string[] }[] = [];
  for (const line of lines) {
    const [, tag, rest] = /^\s*@(\w+)\s?(.*)$/.exec(line) ?? [];
    if (tag) tags.push({ tag, lines: [rest ?? ''] });
    else (tags.at(-1)?.lines ?? about).push(line);
  }
  const doc: DocComment = {
    about: about.join('\n').trim(),
    params: [],
    returns: null,
    deprecated: null,
    examples: [],
  };
  for (const { tag, lines } of tags) {
    if (tag === 'example') {
      // Thụt lề là một phần của ví dụ, chỉ bỏ những dòng trống ở hai đầu.
      doc.examples.push(lines.join('\n').replace(/^\s*\n|\s+$/g, ''));
      continue;
    }
    const text = lines
      .map((line) => line.trim())
      .filter(Boolean)
      .join(' ');
    const [type, afterType] = bracketed(text, '{', '}');
    if (tag === 'param' || tag === 'arg' || tag === 'argument') {
      const [optional, afterName] = bracketed(afterType, '[', ']');
      const name = optional ? optional.split('=')[0] : /^\S*/.exec(afterType)?.[0];
      const rest = optional ? afterName : afterType.slice(name?.length ?? 0);
      if (name) doc.params.push({ name: name.trim(), type, about: withoutDash(rest) });
    } else if (tag === 'returns' || tag === 'return') {
      doc.returns = { type, about: withoutDash(afterType) };
    } else if (tag === 'deprecated') {
      doc.deprecated = text;
    }
  }
  return doc;
}

const withoutDash = (text: string) => text.trim().replace(/^-\s*/, '');

/** Phần nằm trong cặp ngoặc đứng đầu (ngoặc có thể lồng nhau), và phần còn lại. */
function bracketed(text: string, open: string, close: string): [string, string] {
  if (!text.startsWith(open)) return ['', text];
  let depth = 0;
  for (let at = 0; at < text.length; at++) {
    if (text[at] === open) depth++;
    else if (text[at] === close && --depth === 0) {
      return [text.slice(1, at), text.slice(at + 1).trimStart()];
    }
  }
  return ['', text];
}
