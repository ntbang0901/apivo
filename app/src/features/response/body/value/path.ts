import type { Path } from '@/features/parts/jsonPath';

/** Tên gần nhất trên đường đi, để đặt tên cho biến. */
export function lastName(path: Path): string {
  const name = path.findLast((part) => typeof part === 'string');
  return typeof name === 'string' ? name : '';
}
