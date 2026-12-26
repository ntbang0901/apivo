import { nodeOf } from './tree';

let picked: string[] = [];

/** Cây báo những dòng đang được chọn, để lệnh ở tính năng khác làm việc trên đúng chúng. */
export function setPicked(keys: string[]): void {
  picked = keys;
}

/** Những phần tử đang chọn trong cây, bỏ nháp và mẫu. */
export const pickedItems = (): string[] => picked.filter((id) => nodeOf(id));

/** Người dùng đang làm việc trong cây, chứ không phải trong khung soạn. */
export const isInTree = (): boolean => Boolean(document.activeElement?.closest('[role="tree"]'));
