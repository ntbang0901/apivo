import { useMemo } from 'react';
import { recall, useMemory } from '@/state/memory';

/** Mục đang mở không thấp hơn chừng này, không thì chẳng xem được gì. */
export const LEAST_SECTION = 96;

export const sectionKey = (id: string): string => `size section ${id}`;

const storedSize = (id: string): number | null =>
  recall<number | null>(sectionKey(id), null, 'app');

/**
 * Phần chỗ trống mỗi mục mở được chia, tính theo tỉ lệ. Mục chưa từng được kéo thì lấy trung bình của
 * những mục đã kéo.
 */
export function useSectionSizes(open: string[]): (id: string) => number {
  // Đọc để vẽ lại khi người dùng kéo vạch giữa hai mục.
  const [version] = useMemory('size sections', 0, 'app');
  const key = open.join(' ');
  return useMemo(() => {
    void version;
    const known = key.split(' ').flatMap((id) => storedSize(id) ?? []);
    const fallback = known.length ? known.reduce((a, b) => a + b, 0) / known.length : 1;
    return (id: string) => storedSize(id) ?? fallback;
  }, [key, version]);
}
