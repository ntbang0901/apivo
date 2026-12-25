import { type RefObject, useEffect } from 'react';
import type { KeyboardMoveAnnouncementArgs } from 'react-resizable-panels';
import { t } from '@/i18n';
import { type TabData, useTabs } from '@/state/tabs';
import { tabName } from './tabNames';

/** Những gì hàng tab cần thêm mà thư viện không tự làm. */
export function TabStripCare({ area }: { area: RefObject<HTMLDivElement | null> }) {
  const model = useTabs((state) => state.model);
  // biome-ignore lint/correctness/useExhaustiveDependencies: hàng tab đổi mỗi khi `model` đổi
  useEffect(() => {
    const lists = area.current?.querySelectorAll('[data-tab-list]') ?? [];
    lists.forEach((list, index) => {
      const name = t('Các tab, khung {number}', { number: index + 1 });
      list.setAttribute('aria-label', lists.length > 1 ? name : t('Các tab'));
    });
    for (const tab of area.current?.querySelectorAll('[data-tab-selected]') ?? []) {
      tab.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    }
  }, [area, model]);
  useEffect(() => {
    const box = area.current;
    if (!box) return;
    // Chuột thường chỉ có bánh xe dọc, mà hàng tab thì nằm ngang.
    const scroll = (event: WheelEvent) => {
      const list = (event.target as Element).closest('[data-tab-list]');
      if (!list || event.deltaX || event.shiftKey || list.scrollWidth <= list.clientWidth) return;
      list.scrollLeft += event.deltaY;
      event.preventDefault();
    };
    box.addEventListener('wheel', scroll, { passive: false });
    return () => box.removeEventListener('wheel', scroll);
  }, [area]);
  return null;
}

/** Lời đọc cho trình đọc màn hình khi chuyển tab bằng bàn phím. */
export function describeMove(move: KeyboardMoveAnnouncementArgs<TabData>): string {
  const { type, tab, targetIndex, targetCount } = move;
  const name = tabName(tab.data);
  if (type === 'drop') return t('Đã chuyển tab {name}', { name });
  if (type === 'cancel') return t('Tab {name} vẫn ở chỗ cũ', { name });
  if (type === 'start') {
    return t('Đang chuyển tab {name}. Mũi tên để chọn chỗ, Enter để thả, Escape để thôi.', {
      name,
    });
  }
  return t('Chỗ {number} trên {count}', { number: targetIndex + 1, count: targetCount });
}
