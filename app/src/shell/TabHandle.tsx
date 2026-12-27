import clsx from 'clsx';
import { Pin, Plus, X } from 'lucide-react';
import type { ComponentProps, MouseEvent } from 'react';
import type { TabRenderProps } from 'react-resizable-panels';
import { t } from '@/i18n';
import { useDocs } from '@/state/docs';
import { hasUnsaved } from '@/state/drafts';
import { itemOf, openOf } from '@/state/examples';
import { keepTab, type TabData, tabsetOf, togglePin } from '@/state/tabs';
import { IconButton } from '@/ui/Button';
import { ContextMenu, type MenuEntry } from '@/ui/Menu';
import { Tooltip } from '@/ui/Tooltip';
import { contributions, findCommand, runCommand } from './registry';
import { shortcutOf, useShortcut } from './shortcuts';
import styles from './TabHandle.module.css';
import { TabLabel } from './TabLabel';
import {
  closableTabs,
  dropChanges,
  isItemTab,
  othersOf,
  rightOf,
  savedTabs,
  tabWork,
} from './tabActions';
import { kindOf, tabAddress, tabName, tabPlace } from './tabNames';

interface Props {
  tab: TabData;
  handle: TabRenderProps;
}

export function TabHandle({ tab, handle }: Props) {
  const kind = kindOf(tab);
  if (!kind) return <div {...handle} />;
  return (
    <ContextMenu items={() => tabMenu(tab, kind.menu?.(tab) ?? [])}>
      <Body tab={tab} handle={handle} />
    </ContextMenu>
  );
}

/** Nhận thêm những gì menu chuột phải gắn vào. */
function Body({ tab, handle, className, ...menu }: Props & ComponentProps<'div'>) {
  return (
    <Tooltip content={<About tab={tab} />}>
      {/* biome-ignore lint/a11y/noStaticElementInteractions: `handle` mang theo role="tab" và bàn phím */}
      <div
        {...menu}
        {...handle}
        className={clsx(
          handle.className,
          className,
          tab.preview && styles.temporary,
          tab.pinned && styles.pinned,
        )}
        onAuxClick={(event) => event.button === 1 && void tabWork.close(tab)}
        onDoubleClick={() => keepTab(tab)}
      >
        <span className={styles.label}>
          <TabLabel tab={tab} />
        </span>
        <CornerButton tab={tab} />
      </div>
    </Tooltip>
  );
}

/** Nút đóng, dấu chưa lưu, hoặc cái ghim. */
function CornerButton({ tab }: { tab: TabData }) {
  const dirty = useDocs(({ docs }) => hasUnsaved(docs[itemOf(tab) ?? '']));
  const label = tab.pinned
    ? t('Bỏ ghim tab')
    : dirty
      ? t('Đóng tab, có thay đổi chưa lưu')
      : t('Đóng tab');
  const Icon = tab.pinned ? Pin : X;
  const act = (event: MouseEvent) => {
    event.stopPropagation();
    if (tab.pinned) togglePin(tab);
    else void tabWork.close(tab);
  };
  return (
    <button
      type="button"
      tabIndex={-1}
      aria-label={label}
      className={clsx(styles.close, dirty && styles.dirty)}
      onClick={act}
    >
      <Icon size={13} aria-hidden />
    </button>
  );
}

function About({ tab }: { tab: TabData }) {
  const dirty = useDocs(({ docs }) => hasUnsaved(docs[itemOf(tab) ?? '']));
  const lines = [tabPlace(tab), tabAddress(tab), dirty && t('Chưa lưu')].filter(
    (line): line is string => Boolean(line),
  );
  return (
    <span className={styles.about}>
      <span className={styles.full}>{tabName(tab)}</span>
      {lines.map((line) => (
        <span key={line} className={styles.line}>
          {line}
        </span>
      ))}
    </span>
  );
}

function tabMenu(tab: TabData, own: MenuEntry[]): MenuEntry[] {
  const alone = (tabsetOf(tab)?.tabs.length ?? 0) < 2;
  const open = openOf(tab);
  const keys = (id: string) => {
    const command = findCommand(id);
    return command && shortcutOf(command);
  };
  const run = (work: (tab: TabData) => unknown) => () => void work(tab);
  return [
    { label: t('Đóng'), shortcut: keys('tab.close'), onSelect: run(tabWork.close) },
    {
      label: t('Đóng các tab khác'),
      disabled: othersOf(tab).length === 0,
      onSelect: run(tabWork.closeOthers),
    },
    {
      label: t('Đóng các tab bên phải'),
      disabled: rightOf(tab).length === 0,
      onSelect: run(tabWork.closeRight),
    },
    {
      label: t('Đóng các tab đã lưu'),
      disabled: savedTabs().length === 0,
      onSelect: run(tabWork.closeSaved),
    },
    {
      label: t('Đóng tất cả'),
      disabled: closableTabs().length === 0,
      onSelect: run(tabWork.closeAll),
    },
    '-',
    { label: tab.pinned ? t('Bỏ ghim tab') : t('Ghim tab'), onSelect: run(togglePin) },
    tab.preview && { label: t('Giữ tab này'), onSelect: run(keepTab) },
    isItemTab(tab) && { label: t('Nhân đôi tab'), onSelect: run(tabWork.duplicate) },
    open &&
      hasUnsaved(open) && {
        label: t('Bỏ thay đổi chưa lưu'),
        onSelect: () => void dropChanges(open.id),
      },
    '-',
    { label: t('Tách sang phải'), disabled: alone, onSelect: run(tabWork.splitRight) },
    { label: t('Tách xuống dưới'), disabled: alone, onSelect: run(tabWork.splitDown) },
    own.some(Boolean) && '-',
    ...own,
  ];
}

/** Bấm là có request mới ngay. Loại khác nằm trong menu chuột phải, và ở nút New của thanh bên. */
export function NewTabButton() {
  const shortcut = useShortcut('request.new');
  return (
    <ContextMenu items={newEntries}>
      <IconButton
        label={t('Tạo request mới')}
        tooltip={
          <span className={styles.about}>
            <span>{t('Tạo request mới')}</span>
            <span className={styles.line}>{t('Chuột phải để tạo loại khác')}</span>
          </span>
        }
        shortcut={shortcut}
        icon={Plus}
        size="sm"
        onClick={() => runCommand('request.new')}
      />
    </ContextMenu>
  );
}

const newEntries = (): MenuEntry[] => [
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
];
