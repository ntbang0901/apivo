import { useEffect } from 'react';
import { create } from 'zustand';
import { t } from '@/i18n';
import { goToTab, tabKey, useTabs } from '@/state/tabs';
import { TabRow } from './TabRow';
import { useOpenTabs } from './TabSearch';
import styles from './TabSwitcher.module.css';

const useSwitcher = create<{ index: number | null }>(() => ({ index: null }));

const finish = (go: boolean) => {
  const { index } = useSwitcher.getState();
  useSwitcher.setState({ index: null });
  const key = index === null ? undefined : useTabs.getState().recent[index];
  if (go && key) goToTab(key);
};

/** One press goes to the last viewed tab; holding the modifier walks on through the list. */
export function stepRecent(step: 1 | -1): void {
  const count = useTabs.getState().recent.length;
  if (count < 2) return;
  useSwitcher.setState(({ index }) => ({ index: (count + (index ?? 0) + step) % count }));
}

export function TabSwitcher() {
  const { index } = useSwitcher();
  const isOpen = index !== null;
  useEffect(() => {
    if (!isOpen) return;
    const onKeyUp = ({ metaKey, ctrlKey, altKey }: KeyboardEvent) => {
      if (!metaKey && !ctrlKey && !altKey) finish(true);
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== 'Escape') return;
      event.preventDefault();
      event.stopPropagation();
      finish(false);
    };
    const cancel = () => finish(false);
    window.addEventListener('keyup', onKeyUp, { capture: true });
    window.addEventListener('keydown', onKeyDown, { capture: true });
    window.addEventListener('blur', cancel);
    return () => {
      window.removeEventListener('keyup', onKeyUp, { capture: true });
      window.removeEventListener('keydown', onKeyDown, { capture: true });
      window.removeEventListener('blur', cancel);
    };
  }, [isOpen]);
  return isOpen && <List index={index} />;
}

function List({ index }: { index: number }) {
  const tabs = useOpenTabs();
  return (
    <div role="listbox" aria-label={t('Recent tabs')} tabIndex={-1} className={styles.popup}>
      {tabs.map((tab, at) => (
        <TabRow
          key={tabKey(tab)}
          id={`recent-${at}`}
          tab={tab}
          current={at === index}
          onPoint={() => {}}
          onChoose={() => {
            useSwitcher.setState({ index: at });
            finish(true);
          }}
        />
      ))}
    </div>
  );
}
