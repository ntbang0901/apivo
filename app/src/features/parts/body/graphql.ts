const TOKENS = /#[^\n]*|"""[\s\S]*?(?:"""|$)|"(?:\\.|[^"\\\n])*"?|[{}]|[A-Za-z_]\w*/g;
const KINDS = new Set(['query', 'mutation', 'subscription']);

/** Operation names, for choosing which to run when a document has several. */
export function operationNames(document: string): string[] {
  const names: string[] = [];
  let depth = 0;
  let previous = '';
  for (const [token] of document.matchAll(TOKENS)) {
    if (token === '{') depth++;
    else if (token === '}') depth--;
    else if (/^["#]/.test(token)) continue;
    else if (depth === 0 && KINDS.has(previous)) names.push(token);
    previous = token;
  }
  return names;
}
