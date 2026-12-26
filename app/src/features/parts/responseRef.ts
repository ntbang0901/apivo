import { quoteArgument } from '@/editor/expression';
import type { TreeNode } from '@/engine/api';

/** Đủ để không trùng trong một workspace, mà tên vẫn đọc được. */
const ID_PART = 8;

/**
 * Viết `{{$response(…)}}`. Phần đầu của ID đi kèm tên, để đổi tên request hay có hai request trùng tên
 * thì vẫn trỏ đúng chỗ. `null` khi tên hoặc đường dẫn có ký tự không viết được bên trong `{{ }}`.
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
