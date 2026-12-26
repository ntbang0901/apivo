import clsx from 'clsx';
import { X } from 'lucide-react';
import type { MouseEvent, ReactElement } from 'react';
import type { TabRenderProps } from 'react-resizable-panels';
import { t } from '@/i18n';
import { useDocs } from '@/state/docs';
import { hasUnsaved } from '@/state/drafts';
import { allTabs, pinTab, splitTab, type TabData, tabKey, tabsets, useTabs } from '@/state/tabs';
import { ContextMenu, Menu, type MenuEntry } from '@/ui/Menu';
import { closeTabs } from './closing';
import { contributions, findCommand, runCommand } from './registry';
import { shortcutOf } from './shortcuts';
import styles from './TabHandle.module.css';

interface Props {
  tab: TabData;
  handle: TabRenderProps;
}

export function TabHandle({ tab, handle }: Props) {
  const dirty = useDocs(({ docs }) => tab.type === 'item' && hasUnsaved(docs[tab.id]));
  const kind = contributions('tabs').find(({ type }) => type === tab.type);
  if (!kind) return <div {...handle} />;
  const Label = kind.label;
  const close = (event: MouseEvent) => {
    event.stopPropagation();
    void closeTabs([tab]);
  };
  return (
    <ContextMenu items={() => tabMenu(tab, kind.menu?.(tab) ?? [])}>
      {/* biome-ignore lint/a11y/noStaticElementInteractions: `handle` mang theo role="tab" và bàn phím */}
      <div
        {...handle}
        className={clsx(handle.className, tab.preview && styles.temporary)}
        onAuxClick={(event) => event.button === 1 && close(event)}
        onDoubleClick={() => pinTab(tab)}
      >
        <Label tab={tab} />
        <button
          type="button"
          tabIndex={-1}
          aria-label={dirty ? t('Đóng tab, có thay đổi chưa lưu') : t('Đóng tab')}
          className={clsx(styles.close, dirty && styles.dirty)}
          onClick={close}
        >
          <X size={13} aria-hidden />
        </button>
      </div>
    </ContextMenu>
  );
}

function tabMenu(tab: TabData, own: MenuEntry[]): MenuEntry[] {
  const all = allTabs();
  const key = tabKey(tab);
  const set = tabsets(useTabs.getState().model.root).find(({ tabs }) =>
    tabs.some(({ id }) => id === key),
  );
  const inSet = set?.tabs.map(({ data }) => data) ?? [];
  const after = inSet.slice(inSet.findIndex((other) => tabKey(other) === key) + 1);
  const close = findCommand('tab.close');
  return [
    {
      label: t('Đóng'),
      shortcut: close && shortcutOf(close),
      onSelect: () => void closeTabs([tab]),
    },
    {
      label: t('Đóng các tab khác'),
      disabled: all.length < 2,
      onSelect: () => void closeTabs(all.filter((other) => tabKey(other) !== key)),
    },
    {
      label: t('Đóng các tab bên phải'),
      disabled: after.length === 0,
      onSelect: () => void closeTabs(after),
    },
    { label: t('Đóng tất cả'), onSelect: () => void closeTabs(all) },
    '-',
    {
      label: t('Tách sang phải'),
      disabled: inSet.length < 2,
      onSelect: () => splitTab(tab, 'right'),
    },
    {
      label: t('Tách xuống dưới'),
      disabled: inSet.length < 2,
      onSelect: () => splitTab(tab, 'bottom'),
    },
    tab.preview && { label: t('Giữ tab này'), onSelect: () => pinTab(tab) },
    own.some(Boolean) && '-',
    ...own,
  ];
}

/** Danh sách mọi thứ tạo mới được. */
export function NewMenu({ children }: { children: ReactElement }) {
  return (
    <Menu
      items={() => [
        ...contributions('creators').map(({ title, icon, command, run }) => {
          const known = command ? findCommand(command) : undefined;
          return {
            label: title(),
            icon,
            shortcut: known && shortcutOf(known),
            onSelect: () => void run(),
          };
        }),
        '-',
        { label: t('Mở lại tab vừa đóng'), onSelect: () => runCommand('tab.reopen') },
      ]}
    >
      {children}
    </Menu>
  );
}
