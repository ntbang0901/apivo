import { quoteArgument } from '@/editor/expression';
import type { TreeNode } from '@/engine/api';

/** Enough to not clash within a workspace while the name stays readable. */
const ID_PART = 8;

/**
 * Writes `{{$response(…)}}`. The start of the ID goes with the name, so renaming or two requests of one name
 * still point right. `null` when the name or path has characters that cannot be written inside `{{ }}`.
 */
export function responseRef(
  { id, name }: Pick<TreeNode, 'id' | 'name'>,
  path: string,
  resend = '',
): string | null {
  const args = [`${name.replace(/[{}]/g, '')} #${id.slice(0, ID_PART)}`, path, resend];
  while (args.length > 1 && !args.at(-1)) args.pop();
  const text = `$response(${args.map(quoteArgument).join(', ')})`;
  return /[{}\n]/.test(text) ? null : `{{${text}}}`;
}
