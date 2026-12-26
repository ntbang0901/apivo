import type { CompareRules, ExampleDoc } from '@/engine/api';
import { ownerOf } from '@/state/examples';
import { amendExample } from '../../parts/examples';
import { undoable } from '../../parts/undo';

export const NO_RULES: CompareRules = { ignored: [], anyOrder: false, key: '', keyOrder: false };

/** Đổi cách so đi kèm một ví dụ. Lưu ngay, vì đây là việc bấm một nút chứ không phải chữ đang soạn. */
export async function changeRules(
  { id }: ExampleDoc,
  rules: CompareRules,
  title: string,
): Promise<void> {
  // Request theo bản gốc dùng chung ví dụ, nên cách so được ghi ở nơi giữ ví dụ đó.
  const request = ownerOf(id);
  if (!request) return;
  const old = await amendExample(request, id, { rules });
  if (old) undoable(title, () => amendExample(request, id, { rules: old.rules }));
}

export const withIgnored = (rules: CompareRules, place: string): CompareRules => ({
  ...rules,
  ignored: [...new Set([...rules.ignored, place])],
});

export const withoutIgnored = (rules: CompareRules, place: string): CompareRules => ({
  ...rules,
  ignored: rules.ignored.filter((one) => one !== place),
});
