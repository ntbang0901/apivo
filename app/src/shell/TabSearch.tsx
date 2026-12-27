import { Popover } from '@base-ui/react/popover';
import { Search } from 'lucide-react';
import { Fragment, type KeyboardEvent, useState } from 'react';
import { t } from '@/i18n';
import { score } from '@/search/match';
import { useClosedTabs } from '@/state/closedTabs';
import { useDocs } from '@/state/docs';
import { allTabs, goToTab, reopenClosedTab, type TabData, tabKey, useTabs } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { openDialog } from '@/ui/dialogs';
import { discardTabs } from './closing';
import { saveTabs } from './saveTabs';
import { TabRow } from './TabRow';
import styles from './TabSearch.module.css';
import { tabWork } from './tabActions';
import { tabAddress, tabName, tabPlace } from './tabNames';
import { isUnsavedTab } from './unsavedTabs';

/** Mũi tên cuối hàng tab, ưu tiên hàng đang làm việc. */
const arrow = () =>
  document.querySelector<HTMLElement>('[data-tabset-active] [data-tab-search]') ??
  document.querySelector<HTMLElement>('[data-tab-search]');

export const openTabSearch = () => {
  const anchor = arrow();
  return openDialog((close) => <TabSearch anchor={anchor} close={close} />);
};

interface Group {
  name: string;
  tabs: TabData[];
}

/** Tab đang mở gom theo collection chứa nó, nhóm có tab vừa xem đứng đầu. */
function grouped(tabs: TabData[]): Group[] {
  const groups = new Map<string, TabData[]>();
  for (const tab of tabs) {
    const name = tabPlace(tab).split(' › ')[0] || t('Khác');
    groups.set(name, [...(groups.get(name) ?? []), tab]);
  }
  return [...groups].map(([name, list]) => ({ name, tabs: list }));
}

/** Mọi tab đang mở ở mọi khung, rồi tới những tab vừa đóng. */
function TabSearch({ anchor, close }: { anchor: HTMLElement | null; close: () => void }) {
  const [query, setQuery] = useState('');
  const [wanted, setCurrent] = useState(0);
  // Phím cách là gõ dấu cách trong ô tìm, trừ khi vừa đi bằng mũi tên tới một dòng.
  const [walked, setWalked] = useState(false);
  // Dấu tích giữ nguyên khi đổi chữ tìm, nên nằm ngoài danh sách đang hiện.
  const [picked, setPicked] = useState<ReadonlySet<string>>(new Set());
  // Tên trên tab đổi theo cây và theo những gì đang gõ.
  useTree();
  useDocs();
  const all = useOpenTabs();
  const groups = grouped(find(query, all));
  const open = groups.flatMap(({ tabs }) => tabs);
  const closed = find(query, useClosedTabs());
  const list = [...open, ...closed];
  const current = Math.min(wanted, list.length - 1);
  const chosen = all.filter((tab) => picked.has(tabKey(tab)) && isUnsavedTab(tab));
  const pickable = (index: number) => {
    const tab = list[index];
    return tab !== undefined && index < open.length && isUnsavedTab(tab);
  };

  const toggle = (tab: TabData) =>
    setPicked((now) => {
      const next = new Set(now);
      if (!next.delete(tabKey(tab))) next.add(tabKey(tab));
      return next;
    });
  const go = (index: number) => {
    const tab = list[index];
    if (!tab) return;
    close();
    // Khung nổi trả tiêu điểm về chỗ cũ lúc đóng, nên phải đợi nó xong.
    setTimeout(() => (index < open.length ? goToTab(tabKey(tab)) : reopenClosedTab(tab)));
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing || !(event.target instanceof HTMLInputElement)) return;
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    const tab = list[current];
    if (step) {
      setCurrent((list.length + current + step) % Math.max(list.length, 1));
      setWalked(true);
    } else if (event.key === 'Enter') go(current);
    else if (event.key === ' ' && walked && tab && pickable(current)) toggle(tab);
    else return;
    event.preventDefault();
  };
  const row = (tab: TabData, index: number) => (
    <TabRow
      key={tabKey(tab)}
      id={`tab-row-${index}`}
      tab={tab}
      current={index === current}
      checked={pickable(index) ? picked.has(tabKey(tab)) : undefined}
      withPlace={index >= open.length}
      onPoint={() => setCurrent(index)}
      onChoose={() => (pickable(index) ? toggle(tab) : go(index))}
      onOpen={() => go(index)}
      onClose={index < open.length ? () => void tabWork.close(tab) : undefined}
    />
  );
  const act = (work: (tabs: TabData[]) => unknown) => () => {
    close();
    // Việc tiếp theo có thể mở hộp thoại, nên khung này đóng hẳn đã.
    setTimeout(() => void work(chosen));
  };
  const unavailable = chosen.length ? undefined : t('Chọn ít nhất một tab');

  let index = 0;
  return (
    <Popover.Root open onOpenChange={(next) => !next && close()}>
      <Popover.Portal>
        <Popover.Positioner
          anchor={anchor}
          side="bottom"
          align="end"
          sideOffset={4}
          className={styles.positioner}
        >
          <Popover.Popup
            className={styles.popup}
            aria-label={t('Tìm trong các tab')}
            finalFocus={() => anchor}
            onKeyDown={onKeyDown}
          >
            <div className={styles.search}>
              <Search size={14} aria-hidden />
              <input
                role="combobox"
                aria-expanded
                aria-controls="tab-rows"
                aria-activedescendant={list.length ? `tab-row-${current}` : undefined}
                aria-label={t('Tìm theo tên, chỗ nằm hoặc URL')}
                placeholder={t('Tìm một tab')}
                value={query}
                autoComplete="off"
                spellCheck={false}
                onChange={(event) => {
                  setQuery(event.target.value);
                  setCurrent(0);
                  setWalked(false);
                }}
              />
            </div>
            <div
              id="tab-rows"
              role="listbox"
              aria-label={t('Các tab')}
              aria-multiselectable
              tabIndex={-1}
              className={styles.list}
            >
              {groups.map(({ name, tabs }) => (
                <Fragment key={name}>
                  <h3 className={styles.heading}>{name}</h3>
                  {tabs.map((tab) => row(tab, index++))}
                </Fragment>
              ))}
              {closed.length > 0 && <h3 className={styles.heading}>{t('Vừa đóng')}</h3>}
              {closed.map((tab, at) => row(tab, open.length + at))}
              {list.length === 0 && (
                <p className={styles.none}>
                  {query ? t('Không tìm thấy gì khớp') : t('Chưa mở tab nào')}
                </p>
              )}
            </div>
            {all.some(isUnsavedTab) && (
              <div className={styles.actions}>
                <Button
                  size="sm"
                  variant="primary"
                  unavailable={unavailable}
                  onClick={act(saveTabs)}
                >
                  {t('Lưu {count} tab', { count: chosen.length })}
                </Button>
                <Button size="sm" unavailable={unavailable} onClick={act(discardTabs)}>
                  {t('Bỏ {count} tab', { count: chosen.length })}
                </Button>
              </div>
            )}
          </Popover.Popup>
        </Popover.Positioner>
      </Popover.Portal>
    </Popover.Root>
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
