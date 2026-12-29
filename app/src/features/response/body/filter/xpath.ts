import { t } from '@/i18n';

export class ExpressionError extends Error {
  /** The error position in the expression, in characters, counted from 0. */
  readonly at: number | null;

  constructor(message: string, at: number | null = null) {
    super(message);
    this.name = 'ExpressionError';
    this.at = at;
  }
}

/** This document is never attached to the page, so its scripts do not run. */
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

/** One result per line. */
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

/** A prefix may be declared on an element deep inside. */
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
 * XPath 1.0 treats an unprefixed name as in no namespace, so `//item` never finds anything in a document with
 * `xmlns="…"`. Add the prefix to exactly those names.
 */
export function inDefaultSpace(expression: string): string {
  const tokens = [...expression.matchAll(TOKEN)].map(([token]) => token);
  const solid = tokens
    .map((token, index) => ({ token, index }))
    .filter(({ token }) => token.trim());
  // A clause just ended, so a following `or` or `*` is an operator, not a name.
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

/** The first unmatched bracket or quote. */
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
