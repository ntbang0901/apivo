/**
 * Những lựa chọn chỉ sống trong khung của một tab: chữ lọc, mức phóng, chỗ cuộn. Tab khuất có thể bị gỡ
 * khỏi trang, nên chúng nằm ở đây để quay lại là thấy y như cũ. Đóng tab thì bỏ.
 */
import { createContext, type RefCallback, use, useCallback, useRef, useState } from 'react';
import { currentWorkspace } from '@/engine/client';
import { allTabs, type TabData, tabKey, useTabs } from './tabStore';

const held = new Map<string, Map<string, { of: string; value: unknown }>>();

const nameOf = (tab: TabData): string => `${currentWorkspace()} ${tabKey(tab)}`;

useTabs.subscribe(({ model }, before) => {
  if (model === before.model || !held.size) return;
  const open = new Set(allTabs(model).map(nameOf));
  for (const tab of held.keys()) if (!open.has(tab)) held.delete(tab);
});

/** Tab chứa phần đang vẽ. `null` ở ngoài mọi tab, khi đó không nhớ gì. */
export const HeldIn = createContext<TabData | null>(null);

function useSlot(name: string, of: string) {
  const tab = use(HeldIn);
  const place = tab && nameOf(tab);
  const read = () => {
    const last = place ? held.get(place)?.get(name) : undefined;
    return last?.of === of ? last : undefined;
  };
  const write = (value: unknown) => {
    if (!place) return;
    const mine = held.get(place) ?? new Map();
    held.set(place, mine.set(name, { of, value }));
  };
  const latest = useRef({ read, write });
  latest.current = { read, write };
  return latest;
}

/**
 * Như `useState`, nhưng còn nguyên khi tab bị gỡ rồi dựng lại. `of` là thứ mà giá trị nói về, đổi rồi thì
 * bắt đầu lại từ `initial`.
 */
export function useHeld<T>(
  name: string,
  initial: T,
  of = '',
): [T, (next: T | ((old: T) => T)) => void] {
  const slot = useSlot(name, of);
  const [value, setValue] = useState<T>(() => {
    const last = slot.current.read();
    return last ? (last.value as T) : initial;
  });
  const now = useRef(value);
  const change = useCallback(
    (next: T | ((old: T) => T)) => {
      now.current = typeof next === 'function' ? (next as (old: T) => T)(now.current) : next;
      setValue(now.current);
      slot.current.write(now.current);
    },
    [slot],
  );
  return [value, change];
}

/** Nội dung về trễ thì khung chưa đủ dài để cuộn tới chỗ cũ, nên đợi thêm chừng này mili giây. */
const PATIENCE = 2000;

/** Gắn vào khung cuộn để nó về lại chỗ đang xem. */
export function useHeldScroll(name: string): RefCallback<HTMLElement> {
  const slot = useSlot(`scroll ${name}`, '');
  return useCallback(
    (box: HTMLElement | null) => {
      if (!box) return;
      const last = slot.current.read();
      const back = last ? goBack(box, last.value as Spot) : null;
      const note = () => {
        // Khung khuất thì WebKit trả chỗ cuộn là 0, còn khung chưa đủ dài thì chưa về được chỗ cũ.
        if (!box.clientHeight || back?.isWaiting()) return;
        slot.current.write({ top: box.scrollTop, left: box.scrollLeft });
      };
      box.addEventListener('scroll', note, { passive: true });
      return () => {
        back?.stop();
        box.removeEventListener('scroll', note);
      };
    },
    [slot],
  );
}

interface Spot {
  top: number;
  left: number;
}

/** Nghe từng thay đổi của khung, vì cả hai loại tin này đều tới trước lượt vẽ: không ai thấy chỗ sai. */
function goBack(box: HTMLElement, { top, left }: Spot) {
  let placed = box.scrollTop;
  let isDone = false;
  const isMoved = () => Math.abs(box.scrollTop - placed) > 1;
  const place = () => {
    // Người dùng đã tự cuộn thì không kéo họ về.
    if (isMoved()) return stop();
    box.scrollTop = top;
    box.scrollLeft = left;
    placed = box.scrollTop;
    if (Math.abs(placed - top) <= 1) stop();
  };
  const filled = new MutationObserver(place);
  const shown = new ResizeObserver(place);
  const stop = () => {
    isDone = true;
    clearTimeout(timer);
    filled.disconnect();
    shown.disconnect();
  };
  const timer = setTimeout(stop, PATIENCE);
  filled.observe(box, { childList: true, subtree: true, attributeFilter: ['style'] });
  shown.observe(box);
  place();
  return { stop, isWaiting: () => !isDone && !isMoved() };
}
