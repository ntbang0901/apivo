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
import { creatorEntries } from './creators';
import { findCommand, runCommand } from './registry';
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

/** Takes what the context menu attaches to it. */
function Body({ tab, handle, className, ...menu }: Props & ComponentProps<'div'>) {
  return (
    <Tooltip content={<About tab={tab} />}>
      {/* biome-ignore lint/a11y/noStaticElementInteractions: `handle` carries role="tab" and the keyboard */}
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

/** The close button, unsaved mark, or pin. */
function CornerButton({ tab }: { tab: TabData }) {
  const dirty = useDocs(({ docs }) => hasUnsaved(docs[itemOf(tab) ?? '']));
  const label = tab.pinned
    ? t('Unpin tab')
    : dirty
      ? t('Close tab, it has unsaved changes')
      : t('Close tab');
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
  const lines = [tabPlace(tab), tabAddress(tab), dirty && t('Unsaved')].filter(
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
    { label: t('Close'), shortcut: keys('tab.close'), onSelect: run(tabWork.close) },
    {
      label: t('Close other tabs'),
      disabled: othersOf(tab).length === 0,
      onSelect: run(tabWork.closeOthers),
    },
    {
      label: t('Close tabs to the right'),
      disabled: rightOf(tab).length === 0,
      onSelect: run(tabWork.closeRight),
    },
    {
      label: t('Close saved tabs'),
      disabled: savedTabs().length === 0,
      onSelect: run(tabWork.closeSaved),
    },
    {
      label: t('Close all'),
      disabled: closableTabs().length === 0,
      onSelect: run(tabWork.closeAll),
    },
    '-',
    { label: tab.pinned ? t('Unpin tab') : t('Pin tab'), onSelect: run(togglePin) },
    tab.preview && { label: t('Keep this tab'), onSelect: run(keepTab) },
    isItemTab(tab) && { label: t('Duplicate tab'), onSelect: run(tabWork.duplicate) },
    open &&
      hasUnsaved(open) && {
        label: t('Discard unsaved changes'),
        onSelect: () => void dropChanges(open.id),
      },
    '-',
    { label: t('Split right'), disabled: alone, onSelect: run(tabWork.splitRight) },
    { label: t('Split down'), disabled: alone, onSelect: run(tabWork.splitDown) },
    own.some(Boolean) && '-',
    ...own,
  ];
}

/** Press for a new request at once. Other kinds are in the context menu and the sidebar's New button. */
export function NewTabButton() {
  const shortcut = useShortcut('request.new');
  return (
    <ContextMenu items={newEntries}>
      <IconButton
        label={t('Create a new request')}
        tooltip={
          <span className={styles.about}>
            <span>{t('Create a new request')}</span>
            <span className={styles.line}>{t('Right-click for other types')}</span>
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
  ...creatorEntries(),
  '-',
  { label: t('Reopen closed tab'), onSelect: () => runCommand('tab.reopen') },
];
