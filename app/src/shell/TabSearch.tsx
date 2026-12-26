import { Dialog as Base } from '@base-ui/react/dialog';
import { Search } from 'lucide-react';
import { type KeyboardEvent, useState } from 'react';
import { t } from '@/i18n';
import { score } from '@/search/match';
import { useClosedTabs } from '@/state/closedTabs';
import { useDocs } from '@/state/docs';
import { allTabs, goToTab, reopenClosedTab, type TabData, tabKey, useTabs } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { openDialog } from '@/ui/dialogs';
import { dismissing } from '@/ui/dismiss';
import { TabRow } from './TabRow';
import styles from './TabSearch.module.css';
import { tabWork } from './tabActions';
import { tabAddress, tabName, tabPlace } from './tabNames';

export const openTabSearch = () => openDialog((close) => <TabSearch close={close} />);

/** Mọi tab đang mở ở mọi khung, rồi tới những tab vừa đóng. */
function TabSearch({ close }: { close: () => void }) {
  const [query, setQuery] = useState('');
  const [wanted, setCurrent] = useState(0);
  // Tên trên tab đổi theo cây và theo những gì đang gõ.
  useTree();
  useDocs();
  const open = find(query, useOpenTabs());
  const closed = find(query, useClosedTabs());
  const list = [...open, ...closed];
  const current = Math.min(wanted, list.length - 1);

  const choose = (index: number) => {
    const tab = list[index];
    if (!tab) return;
    close();
    // Hộp thoại trả tiêu điểm về chỗ cũ lúc đóng, nên phải đợi nó xong.
    setTimeout(() => (index < open.length ? goToTab(tabKey(tab)) : reopenClosedTab(tab)));
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step) {
      event.preventDefault();
      setCurrent((list.length + current + step) % Math.max(list.length, 1));
    } else if (event.key === 'Enter' && event.target instanceof HTMLInputElement) {
      event.preventDefault();
      choose(current);
    }
  };
  const rows = (tabs: TabData[], from: number) =>
    tabs.map((tab, at) => (
      <TabRow
        key={tabKey(tab)}
        id={`tab-row-${from + at}`}
        tab={tab}
        current={from + at === current}
        onPoint={() => setCurrent(from + at)}
        onChoose={() => choose(from + at)}
        onClose={from ? undefined : () => void tabWork.close(tab)}
      />
    ));

  return (
    <Base.Root open onOpenChange={dismissing(close)}>
      <Base.Portal>
        <Base.Backdrop className={styles.backdrop} />
        <Base.Popup
          className={styles.popup}
          aria-label={t('Tìm trong các tab')}
          onKeyDown={onKeyDown}
        >
          <div className={styles.search}>
            <Search size={16} aria-hidden />
            <input
              role="combobox"
              aria-expanded
              aria-controls="tab-rows"
              aria-activedescendant={list.length ? `tab-row-${current}` : undefined}
              aria-label={t('Tìm theo tên, chỗ nằm hoặc URL')}
              placeholder={t('Tìm theo tên, chỗ nằm hoặc URL')}
              value={query}
              autoComplete="off"
              spellCheck={false}
              onChange={(event) => {
                setQuery(event.target.value);
                setCurrent(0);
              }}
            />
          </div>
          <div
            id="tab-rows"
            role="listbox"
            aria-label={t('Các tab')}
            tabIndex={-1}
            className={styles.list}
          >
            {open.length > 0 && <h3 className={styles.heading}>{t('Đang mở')}</h3>}
            {rows(open, 0)}
            {closed.length > 0 && <h3 className={styles.heading}>{t('Vừa đóng')}</h3>}
            {rows(closed, open.length)}
            {list.length === 0 && (
              <p className={styles.none}>
                {query ? t('Không tìm thấy gì khớp') : t('Chưa mở tab nào')}
              </p>
            )}
          </div>
        </Base.Popup>
      </Base.Portal>
    </Base.Root>
  );
}

/** Tab vừa xem đứng đầu, vì thường là cái cần quay lại. */
export function useOpenTabs(): TabData[] {
  const { model, recent } = useTabs();
  const known = new Map(allTabs(model).map((tab) => [tabKey(tab), tab]));
  return recent.flatMap((key) => known.get(key) ?? []);
}

function find(query: string, tabs: TabData[]): TabData[] {
  if (!query.trim()) return tabs;
  return tabs
    .map((tab) => ({
      tab,
      points: score(query, tabName(tab), `${tabPlace(tab)} ${tabAddress(tab)}`),
    }))
    .filter(({ points }) => points > 0)
    .toSorted((a, b) => b.points - a.points)
    .map(({ tab }) => tab);
}
