import { type RefObject, useEffect } from 'react';
import type { KeyboardMoveAnnouncementArgs } from 'react-resizable-panels';
import { t } from '@/i18n';
import { followFocus, type TabData, useTabs } from '@/state/tabs';
import { undoLast } from '@/state/undo';
import { tabName } from './tabNames';

/**
 * Thư viện chỉ biết người dùng chạm vào hàng tab. Nội dung tab được vẽ qua portal nên phải báo hộ, không
 * thì phím Gửi, phím Lưu làm việc trên request ở khung bên kia.
 */
function touchPane({ target }: Event): void {
  const pane = (target as Element).closest('[data-tab-panels]')?.closest('[data-tabset]');
  if (pane && !pane.hasAttribute('data-tabset-active')) {
    pane.querySelector('[data-tabset-header]')?.dispatchEvent(new FocusEvent('focusin'));
  }
  setTimeout(followFocus);
}

function showSelected(area: Element | null): void {
  for (const tab of area?.querySelectorAll('[data-tab-selected]') ?? []) {
    tab.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }
}

/** Tab hẹp hơn chừng này mà tên bị cắt thì tên mờ dần thay vì ba chấm (xem CSS của tab). */
const NARROW = 110;

const isCut = (element: Element) => element.scrollWidth > element.clientWidth + 1;

/** Chỉ đổi cách cắt chữ, không đổi lề: đổi lề là đổi bề ngang, rồi lại đo, không bao giờ dừng. */
function markNarrow(tabs: ResizeObserverEntry[]): void {
  for (const { target } of tabs) {
    const tab = target as HTMLElement;
    const clipped = tab.offsetWidth < NARROW && [...tab.querySelectorAll('span')].some(isCut);
    tab.toggleAttribute('data-narrow', clipped);
  }
}

/** Những gì hàng tab cần thêm mà thư viện không tự làm. */
export function TabStripCare({ area }: { area: RefObject<HTMLDivElement | null> }) {
  const model = useTabs((state) => state.model);
  // biome-ignore lint/correctness/useExhaustiveDependencies: hàng tab đổi mỗi khi `model` đổi
  useEffect(() => {
    // Hàng tab hẹp lại thì tab đang xem có thể trôi khỏi chỗ nhìn thấy.
    const observer = new ResizeObserver(() => showSelected(area.current));
    const lists = area.current?.querySelectorAll('[data-tab-list]') ?? [];
    lists.forEach((list, index) => {
      const name = t('Các tab, khung {number}', { number: index + 1 });
      list.setAttribute('aria-label', lists.length > 1 ? name : t('Các tab'));
      observer.observe(list);
    });
    showSelected(area.current);
    const widths = new ResizeObserver(markNarrow);
    for (const tab of area.current?.querySelectorAll('[data-tab]') ?? []) widths.observe(tab);
    return () => {
      observer.disconnect();
      widths.disconnect();
    };
  }, [area, model]);
  useEffect(() => {
    // Trong ô gõ chữ thì phím này là của ô đó, nên chỉ nhận khi đang ở hàng tab hoặc không ở đâu.
    const undo = (event: KeyboardEvent) => {
      const { key, metaKey, ctrlKey, shiftKey, altKey, target } = event;
      if (key.toLowerCase() !== 'z' || !(metaKey || ctrlKey) || shiftKey || altKey) return;
      const onTabs = (target as Element).closest('[data-tabset-header]') !== null;
      if ((!onTabs && target !== document.body) || event.defaultPrevented) return;
      event.preventDefault();
      void undoLast();
    };
    window.addEventListener('keydown', undo);
    return () => window.removeEventListener('keydown', undo);
  }, []);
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
    box.addEventListener('focusin', touchPane);
    box.addEventListener('pointerdown', touchPane);
    return () => {
      box.removeEventListener('wheel', scroll);
      box.removeEventListener('focusin', touchPane);
      box.removeEventListener('pointerdown', touchPane);
    };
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
