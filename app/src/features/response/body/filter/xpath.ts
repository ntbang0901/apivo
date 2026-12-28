import { t } from '@/i18n';

export class ExpressionError extends Error {
  /** Chỗ sai trong biểu thức, theo ký tự, tính từ 0. */
  readonly at: number | null;

  constructor(message: string, at: number | null = null) {
    super(message);
    this.name = 'ExpressionError';
    this.at = at;
  }
}

/** Tài liệu này không bao giờ được gắn vào trang, nên script trong nó không chạy. */
export function parseMarkup(text: string, isHtml: boolean): Document {
  const document = new DOMParser().parseFromString(text, isHtml ? 'text/html' : 'application/xml');
  if (!isHtml && document.querySelector('parsererror')) {
    throw new ExpressionError(
      t("This XML is malformed, so it can't be filtered. Open the Pretty view to see where"),
    );
  }
  return document;
}

const DEFAULT = '_';

/** Mỗi kết quả nằm trên một dòng. */
export function runXPath(document: Document, expression: string): { text: string; count: number } {
  const root = document.documentElement;
  const space = document.contentType === 'text/html' ? null : root?.namespaceURI;
  const resolver = (prefix: string | null) =>
    prefix === DEFAULT ? (space ?? null) : namespaceOf(document, prefix);
  let result: XPathResult;
  try {
    const written = space ? inDefaultSpace(expression) : expression;
    result = document.evaluate(written, document, resolver, XPathResult.ANY_TYPE, null);
  } catch {
    const found = unbalanced(expression);
    const at = found === null ? null : [...expression.slice(0, found)].length;
    throw new ExpressionError(
      at === null
        ? t("This XPath is invalid, or uses a prefix the document doesn't define")
        : t('This character has no match'),
      at,
    );
  }
  if (result.resultType === XPathResult.NUMBER_TYPE) return one(String(result.numberValue));
  if (result.resultType === XPathResult.STRING_TYPE) return one(result.stringValue);
  if (result.resultType === XPathResult.BOOLEAN_TYPE) return one(String(result.booleanValue));
  const found: string[] = [];
  for (let node = result.iterateNext(); node; node = result.iterateNext()) found.push(textOf(node));
  return { text: found.join('\n'), count: found.length };
}

const one = (text: string) => ({ text, count: 1 });

function textOf(node: Node): string {
  if (node instanceof HTMLElement) return node.outerHTML;
  const isWhole = [Node.ELEMENT_NODE, Node.DOCUMENT_NODE, Node.COMMENT_NODE].includes(
    node.nodeType as 1,
  );
  return isWhole ? new XMLSerializer().serializeToString(node) : (node.nodeValue ?? '');
}

/** Tiền tố có thể được khai ở một thẻ nằm sâu bên trong. */
function namespaceOf(document: Document, prefix: string | null): string | null {
  const known = document.documentElement?.lookupNamespaceURI(prefix);
  if (known || !prefix) return known ?? null;
  for (const element of document.getElementsByTagName('*')) {
    const found = element.getAttribute(`xmlns:${prefix}`);
    if (found) return found;
  }
  return null;
}

const TOKEN =
  /"[^"]*"|'[^']*'|[\p{L}_][\p{L}\p{N}_.-]*(?::(?!:)[\p{L}_*][\p{L}\p{N}_.-]*)?|\d[\d.]*|::|\s+|./gsu;
const OPERATORS = ['and', 'or', 'div', 'mod'];

/**
 * XPath 1.0 coi tên không có tiền tố là không thuộc không gian tên nào, nên `//item` không bao giờ
 * thấy gì trong tài liệu có `xmlns="…"`. Thêm tiền tố vào đúng những tên đó.
 */
export function inDefaultSpace(expression: string): string {
  const tokens = [...expression.matchAll(TOKEN)].map(([token]) => token);
  const solid = tokens
    .map((token, index) => ({ token, index }))
    .filter(({ token }) => token.trim());
  // Vừa đọc xong một vế, nên `or` hay `*` đứng tiếp theo là phép tính chứ không phải là tên.
  let operand = false;
  solid.forEach(({ token, index }, place) => {
    if (!/^[\p{L}_]/u.test(token)) {
      operand = token === '*' ? !operand : /^[\p{N}"'.)\]]/u.test(token);
      return;
    }
    if (operand && OPERATORS.includes(token)) {
      operand = false;
      return;
    }
    operand = true;
    const before = solid[place - 1]?.token ?? '';
    const after = solid[place + 1]?.token ?? '';
    const isOther = token.includes(':') || after === '(' || after === '::' || /^[@$]$/.test(before);
    const isAttribute = before === '::' && solid[place - 2]?.token === 'attribute';
    if (!isOther && !isAttribute) tokens[index] = `${DEFAULT}:${token}`;
  });
  return tokens.join('');
}

/** Dấu ngoặc hoặc dấu nháy đầu tiên không có cặp. */
function unbalanced(expression: string): number | null {
  const open: { char: string; at: number }[] = [];
  for (let at = 0; at < expression.length; at++) {
    const char = expression[at] ?? '';
    if (char === '"' || char === "'") {
      const end = expression.indexOf(char, at + 1);
      if (end < 0) return at;
      at = end;
    } else if (char === '[' || char === '(') {
      open.push({ char, at });
    } else if (char === ']' || char === ')') {
      if (open.pop()?.char !== (char === ']' ? '[' : '(')) return at;
    }
  }
  return open[0]?.at ?? null;
}
