import { useMemo } from 'react';
import { recall, useMemory } from '@/state/memory';

/** An open section is no shorter than this, or nothing can be seen. */
export const LEAST_SECTION = 96;

export const sectionKey = (id: string): string => `size section ${id}`;

const storedSize = (id: string): number | null =>
  recall<number | null>(sectionKey(id), null, 'app');

/**
 * The share of free room each open section gets, as ratios. Sections never dragged take the average of
 * dragged ones.
 */
export function useSectionSizes(open: string[]): (id: string) => number {
  // Read to redraw while the user drags the divider between two sections.
  const [version] = useMemory('size sections', 0, 'app');
  const key = open.join(' ');
  return useMemo(() => {
    void version;
    const known = key.split(' ').flatMap((id) => storedSize(id) ?? []);
    const fallback = known.length ? known.reduce((a, b) => a + b, 0) / known.length : 1;
    return (id: string) => storedSize(id) ?? fallback;
  }, [key, version]);
}
