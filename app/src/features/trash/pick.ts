/** Những dòng đang chọn trong một danh sách. */
export interface Picked {
  ids: string[];
  /** Dòng mà phím mũi tên đi từ đó. */
  cursor: string | null;
  /** Đầu kia của vùng chọn bằng Shift. */
  anchor: string | null;
}

export const NOTHING: Picked = { ids: [], cursor: null, anchor: null };

export type PickMode = 'one' | 'range' | 'toggle';

export function pick(order: string[], picked: Picked, id: string, mode: PickMode): Picked {
  if (mode === 'range') {
    const from = Math.max(0, order.indexOf(picked.anchor ?? ''));
    const to = order.indexOf(id);
    const ids = order.slice(Math.min(from, to), Math.max(from, to) + 1);
    return { ids, cursor: id, anchor: picked.anchor ?? id };
  }
  if (mode === 'toggle') {
    const others = picked.ids.filter((one) => one !== id);
    const ids = others.length < picked.ids.length ? others : [...others, id];
    return { ids: order.filter((one) => ids.includes(one)), cursor: id, anchor: id };
  }
  return { ids: [id], cursor: id, anchor: id };
}

/**
 * Bỏ những dòng không còn trong danh sách. Khi không còn dòng nào đang chọn thì chọn dòng thế chỗ
 * dòng cũ, để làm tiếp được mà không phải bấm lại.
 */
export function keepPicked(before: string[], order: string[], picked: Picked): Picked {
  const ids = picked.ids.filter((id) => order.includes(id));
  if (ids.length) {
    const known = (id: string | null) => (id && order.includes(id) ? id : (ids[0] ?? null));
    return { ids, cursor: known(picked.cursor), anchor: known(picked.anchor) };
  }
  const place = Math.max(0, before.indexOf(picked.cursor ?? ''));
  const next = before.slice(place).find((id) => order.includes(id)) ?? order.at(-1);
  const chosen = picked.cursor ? next : order[0];
  return chosen ? pick(order, NOTHING, chosen, 'one') : NOTHING;
}
