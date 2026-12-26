import { ensureSyntaxTree, syntaxTree } from '@codemirror/language';
import type { EditorState } from '@codemirror/state';
import { vaultItemOf } from '@/state/vault';

/**
 * Đoạn script phải thay để đọc một biến thay cho giá trị viết thẳng: cả chuỗi chứa phần đang chọn,
 * hoặc con số đang chọn. `null` khi chỗ đó không phải một giá trị trọn vẹn.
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

/** Lời gọi đọc một biến, hoặc một mục trong két. */
export function readsVariable(name: string): string {
  const item = vaultItemOf(name);
  return item === null
    ? `pm.variables.get(${JSON.stringify(name)})`
    : `await pm.vault.get(${JSON.stringify(item)})`;
}

/**
 * Cách đổi phần đang chọn thành lời gọi đọc `name`. `null` khi đó không phải một giá trị trọn vẹn,
 * hoặc hàm ở chỗ đó không đợi được két trả lời.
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

/** Ở ngoài mọi hàm, hoặc hàm gần nhất là `async`. */
function canAwait(state: EditorState, at: number): boolean {
  const tree = ensureSyntaxTree(state, state.doc.length, 100) ?? syntaxTree(state);
  for (let node = tree.resolveInner(at, 1); node.parent; node = node.parent) {
    // Mọi kiểu hàm đều có danh sách tham số, kể cả hàm viết gọn trong một object.
    if (!node.getChild('ParamList')) continue;
    return /^async\b(?!\s*=>)/.test(state.sliceDoc(node.from, node.from + 40));
  }
  return true;
}
