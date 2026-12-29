import type { Path } from '@/features/parts/jsonPath';

/** The nearest name along the way, to name the variable. */
export function lastName(path: Path): string {
  const name = path.findLast((part) => typeof part === 'string');
  return typeof name === 'string' ? name : '';
}
