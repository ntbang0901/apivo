import type { ScriptPhase } from '@/engine/api';
import { openPlace } from '@/shell/openPlace';
import { type TextSpot, textAt } from '@/state/reveal';
import { nodeOf } from '@/state/tree';

interface ScriptLine {
  /** The place holding the script, as the engine reports it. */
  owner: string | null;
  phase: ScriptPhase;
  /** Counted from 1. */
  line: number | null;
}

/** Opens the right line in the script. `request` is the request that ran it. */
export function showScript(request: string, { owner, phase, line }: ScriptLine): Promise<void> {
  // The engine gives an unsaved request its own ID, which is not in the tree.
  const id = nodeOf(owner)?.id ?? request;
  const pointer = `/scripts/${phase}`;
  return openPlace(id, (doc) => ({ pointer, ...startOf(textAt(doc, pointer), line ?? 1) }));
}

/** The first word of a line. The script may have been shortened after the run. */
function startOf(text: string, line: number): Omit<TextSpot, 'pointer'> {
  const lines = text.split('\n');
  const row = Math.min(line, lines.length) - 1;
  const own = lines[row] ?? '';
  const before = lines.slice(0, row).reduce((sum, { length }) => sum + length + 1, 0);
  const from = before + own.length - own.trimStart().length;
  return { from, to: from };
}
