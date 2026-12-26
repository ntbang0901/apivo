const TOKENS = /#[^\n]*|"""[\s\S]*?(?:"""|$)|"(?:\\.|[^"\\\n])*"?|[{}]|[A-Za-z_]\w*/g;
const KINDS = new Set(['query', 'mutation', 'subscription']);

/** Tên các thao tác, để người dùng chọn cái cần chạy khi tài liệu có nhiều thao tác. */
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
