import type { Doc } from '@/engine/api';
import { openPlace } from '@/shell/openPlace';

/** Mở nơi khai báo và bôi chọn tên biến. Biến do script tạo ra chưa có dòng nào thì tới đầu bảng. */
export function openVariable(scope: string, name: string): Promise<void> {
  return openPlace(scope, (doc) => {
    const row = rowOf(doc, name);
    return { pointer: `/variables/${row ?? 0}/name`, from: 0, to: row === null ? 0 : name.length };
  });
}

/** Trong một nơi, biến cùng tên đứng sau thắng. */
function rowOf(doc: Doc, name: string): number | null {
  if (!('variables' in doc)) return null;
  const row = doc.variables.findLastIndex((one) => one.name === name);
  return row < 0 ? null : row;
}
