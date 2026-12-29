import { ensureSyntaxTree, syntaxTree } from '@codemirror/language';
import type { EditorState } from '@codemirror/state';
import { vaultItemOf } from '@/state/vault';

/**
 * The stretch of script to replace to read a variable instead of a literal: the whole string holding the
 * selection, or the selected number. `null` when it is not a complete value.
 */
export function literalAround(
  code: string,
  from: number,
  to: number,
): { from: number; to: number } | null {
  const chosen = code.slice(from, to);
  const [before, after] = [code[from - 1] ?? '', code[to] ?? ''];
  const isInQuotes = /['"`]/.test(before) && before === after && !chosen.includes(before);
  if (isInQuotes && !chosen.includes('${')) return { from: from - 1, to: to + 1 };
  const isWhole =
    /^(-?\d+(\.\d+)?|(['"])(?:(?!\3).)*\3)$/s.test(chosen) && !/[\w.$]/.test(before + after);
  return isWhole ? { from, to } : null;
}

/** The call that reads a variable, or a vault item. */
export function readsVariable(name: string): string {
  const item = vaultItemOf(name);
  return item === null
    ? `pm.variables.get(${JSON.stringify(name)})`
    : `await pm.vault.get(${JSON.stringify(item)})`;
}

/**
 * How to turn the selection into a call reading `name`. `null` when it is not a complete value, or the
 * function there cannot wait for the vault.
 */
export function readInstead(
  state: EditorState,
  from: number,
  to: number,
  name: string,
): { from: number; to: number; insert: string } | null {
  const literal = literalAround(state.doc.toString(), from, to);
  if (!literal) return null;
  const insert = readsVariable(name);
  if (!insert.startsWith('await ')) return { ...literal, insert };
  if (!canAwait(state, literal.from)) return null;
  const isChained = /^\s*[.[]/.test(state.sliceDoc(literal.to, literal.to + 40));
  return { ...literal, insert: isChained ? `(${insert})` : insert };
}

/** Outside every function, or the nearest function is `async`. */
function canAwait(state: EditorState, at: number): boolean {
  const tree = ensureSyntaxTree(state, state.doc.length, 100) ?? syntaxTree(state);
  for (let node = tree.resolveInner(at, 1); node.parent; node = node.parent) {
    // Every kind of function has a parameter list, including shorthand methods in an object.
    if (!node.getChild('ParamList')) continue;
    return /^async\b(?!\s*=>)/.test(state.sliceDoc(node.from, node.from + 40));
  }
  return true;
}
