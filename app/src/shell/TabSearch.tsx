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

/** The arrow at the end of the tab row, preferring the active row. */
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

/** Open tabs grouped by their collection, the group with the last viewed tab first. */
function grouped(tabs: TabData[]): Group[] {
  const groups = new Map<string, TabData[]>();
  for (const tab of tabs) {
    const name = tabPlace(tab).split(' › ')[0] || t('Other');
    groups.set(name, [...(groups.get(name) ?? []), tab]);
  }
  return [...groups].map(([name, list]) => ({ name, tabs: list }));
}

/** Every open tab in every group, then recently closed ones. */
function TabSearch({ anchor, close }: { anchor: HTMLElement | null; close: () => void }) {
  const [query, setQuery] = useState('');
  const [wanted, setCurrent] = useState(0);
  // Space types a space in the search box, unless you just arrowed to a row.
  const [walked, setWalked] = useState(false);
  // Checks stay when the search text changes, so they live outside the shown list.
  const [picked, setPicked] = useState<ReadonlySet<string>>(new Set());
  // Tab names change with the tree and with what is typed.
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
    // A popover returns focus on closing, so wait for it to finish.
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
    // The next action may open a dialog, so close this completely first.
    setTimeout(() => void work(chosen));
  };
  const unavailable = chosen.length ? undefined : t('Pick at least one tab');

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
            aria-label={t('Search tabs')}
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
                aria-label={t('Search by name, location or URL')}
                placeholder={t('Find a tab')}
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
              aria-label={t('Tabs')}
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
              {closed.length > 0 && <h3 className={styles.heading}>{t('Recently closed')}</h3>}
              {closed.map((tab, at) => row(tab, open.length + at))}
              {list.length === 0 && (
                <p className={styles.none}>{query ? t('Nothing matches') : t('No open tabs')}</p>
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
                  {t('Save {count} {count:tab|tabs}', { count: chosen.length })}
                </Button>
                <Button size="sm" unavailable={unavailable} onClick={act(discardTabs)}>
                  {t('Discard {count} {count:tab|tabs}', { count: chosen.length })}
                </Button>
              </div>
            )}
          </Popover.Popup>
        </Popover.Positioner>
      </Popover.Portal>
    </Popover.Root>
  );
}

/** The last viewed tab comes first, since it is usually the one to return to. */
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
