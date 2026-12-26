/**
 * Chỗ trong danh sách của những mục đứng được trên một hàng rộng `room`. Mục không đứng được thì nơi
 * gọi dồn vào một nút rộng `more`. Mục đang mở (`current`) luôn được đứng.
 */
export function fitting(widths: number[], room: number, more: number, current: number): number[] {
  const all = widths.map((_, index) => index);
  if (widths.reduce((sum, width) => sum + width, 0) <= room) return all;
  let left = room - more - (widths[current] ?? 0);
  const shown = new Set([current]);
  for (const index of all) {
    if (index === current) continue;
    left -= widths[index] ?? 0;
    if (left < 0) break;
    shown.add(index);
  }
  return all.filter((index) => shown.has(index));
}
