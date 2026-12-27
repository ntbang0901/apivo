import { useEffect, useRef, useState } from 'react';
import { writeLater, writeSoon } from '@/state/later';

/** Đủ lâu để không cất chữ gõ dở. Rời ô, đổi workspace, tải lại trang hay tắt app thì cất ngay. */
const HOLD = 60_000;

/**
 * Chữ của một ô tự cất khi rời ô. Ô biến mất mà chưa mất focus, ví dụ khi đóng tab bằng phím tắt, thì
 * chữ vẫn được cất. `key` là tên của lượt ghi, xem `writeLater`.
 */
export function useHeldText(key: string, save: (text: string) => Promise<unknown>) {
  const [draft, setDraft] = useState<string | null>(null);
  const last = useRef(save);
  last.current = save;
  const now = useRef(key);
  now.current = key;
  useEffect(() => () => writeSoon(now.current), []);
  const type = (text: string) => {
    setDraft(text);
    writeLater(key, HOLD, () => last.current(text));
  };
  return { draft, setDraft, type, keep: () => writeSoon(key) };
}
