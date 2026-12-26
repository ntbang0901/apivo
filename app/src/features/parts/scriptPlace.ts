import type { ScriptPhase } from '@/engine/api';
import { openPlace } from '@/shell/openPlace';
import { type TextSpot, textAt } from '@/state/reveal';
import { nodeOf } from '@/state/tree';

interface ScriptLine {
  /** Nơi chứa script, theo báo cáo của phần ruột. */
  owner: string | null;
  phase: ScriptPhase;
  /** Tính từ 1. */
  line: number | null;
}

/** Mở đúng dòng trong script. `request` là request đã chạy script đó. */
export function showScript(request: string, { owner, phase, line }: ScriptLine): Promise<void> {
  // Request chưa lưu thì phần ruột đặt cho nó một ID riêng, không có trong cây.
  const id = nodeOf(owner)?.id ?? request;
  const pointer = `/scripts/${phase}`;
  return openPlace(id, (doc) => ({ pointer, ...startOf(textAt(doc, pointer), line ?? 1) }));
}

/** Chữ đầu tiên của một dòng. Script có thể đã được sửa ngắn đi sau lần chạy. */
function startOf(text: string, line: number): Omit<TextSpot, 'pointer'> {
  const lines = text.split('\n');
  const row = Math.min(line, lines.length) - 1;
  const own = lines[row] ?? '';
  const before = lines.slice(0, row).reduce((sum, { length }) => sum + length + 1, 0);
  const from = before + own.length - own.trimStart().length;
  return { from, to: from };
}
