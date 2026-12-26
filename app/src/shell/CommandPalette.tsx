import { Dialog as Base } from '@base-ui/react/dialog';
import clsx from 'clsx';
import { ChevronRight, Link, Search } from 'lucide-react';
import { type KeyboardEvent, type ReactNode, useMemo, useState } from 'react';
import type { TreeNode } from '@/engine/api';
import { t } from '@/i18n';
import { score } from '@/search/match';
import { openLink, parseLink } from '@/state/links';
import { useSession } from '@/state/session';
import { openSettings } from '@/state/settingsPage';
import { openItem } from '@/state/tabs';
import { nameOf, nodeOf, pathTo, useTree } from '@/state/tree';
import { openDialog } from '@/ui/dialogs';
import { Kbd } from '@/ui/Kbd';
import styles from './CommandPalette.module.css';
import { ItemIcon } from './ItemIcon';
import { contributions, isUsable } from './registry';
import { shortcutOf } from './shortcuts';

interface Entry {
  key: string;
  title: string;
  detail: string;
  picture: ReactNode;
  shortcut?: string | undefined;
  run: (beside: boolean) => void;
}

const SHOWN = 80;

/** Gõ `>` ở đầu để chỉ tìm lệnh và cài đặt. */
export async function openPalette(initial = ''): Promise<void> {
  await openDialog((close) => <CommandPalette initial={initial} close={close} />);
}

function CommandPalette({ initial, close }: { initial: string; close: () => void }) {
  const [query, setQuery] = useState(initial);
  const [current, setCurrent] = useState(0);
  // Ô tìm tự nhận con trỏ sớm hơn lúc Base UI ghi lại chỗ cũ, nên phải tự nhớ chỗ để quay về.
  const [before] = useState(() => document.activeElement);
  const nodes = useTree((state) => state.nodes);
  const items = useMemo(() => itemEntries(nodes), [nodes]);
  const commands = useMemo(commandEntries, []);
  const entries = useMemo(() => find(query, items, commands), [query, items, commands]);

  const choose = (entry: Entry | undefined, beside = false) => {
    if (!entry) return;
    close();
    // Lệnh có thể mở một hộp thoại khác, nên đợi hộp này đóng xong.
    setTimeout(() => entry.run(beside));
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step) {
      event.preventDefault();
      setCurrent((entries.length + current + step) % Math.max(entries.length, 1));
    } else if (event.key === 'Enter') {
      event.preventDefault();
      choose(entries[current], event.metaKey || event.ctrlKey);
    }
  };

  return (
    <Base.Root open onOpenChange={(open) => !open && close()}>
      <Base.Portal>
        <Base.Backdrop className={styles.backdrop} />
        <Base.Popup
          className={styles.popup}
          aria-label={t('Tìm nhanh')}
          finalFocus={() => (before instanceof HTMLElement && before.isConnected ? before : true)}
        >
          <div className={styles.search}>
            <Search size={16} aria-hidden />
            <input
              // biome-ignore lint/a11y/noAutofocus: chữ gõ liền sau phím tắt phải vào đây, không rơi vào cây phía sau
              autoFocus
              role="combobox"
              aria-expanded
              aria-controls="palette"
              aria-activedescendant={entries.length ? `palette-${current}` : undefined}
              aria-label={t('Tìm request, môi trường, lệnh, cài đặt')}
              placeholder={t('Tìm request, môi trường, lệnh, cài đặt. Gõ > để chỉ tìm lệnh')}
              value={query}
              autoComplete="off"
              spellCheck={false}
              onChange={(event) => {
                setQuery(event.target.value);
                setCurrent(0);
              }}
              onKeyDown={onKeyDown}
            />
          </div>
          <div id="palette" role="listbox" aria-label={t('Kết quả')} className={styles.list}>
            {entries.map((entry, index) => (
              <Row
                key={entry.key}
                id={`palette-${index}`}
                entry={entry}
                current={index === current}
                onPoint={() => setCurrent(index)}
                onChoose={(beside) => choose(entry, beside)}
              />
            ))}
            {entries.length === 0 && <p className={styles.none}>{t('Không tìm thấy gì khớp')}</p>}
          </div>
        </Base.Popup>
      </Base.Portal>
    </Base.Root>
  );
}

interface RowProps {
  id: string;
  entry: Entry;
  current: boolean;
  onPoint: () => void;
  onChoose: (beside: boolean) => void;
}

function Row({ id, entry, current, onPoint, onChoose }: RowProps) {
  return (
    // biome-ignore lint/a11y/useKeyWithClickEvents: phím mũi tên và Enter do ô tìm phía trên nhận
    <div
      ref={(row) => {
        if (current) row?.scrollIntoView({ block: 'nearest' });
      }}
      id={id}
      role="option"
      tabIndex={-1}
      aria-selected={current}
      className={clsx(styles.row, current && styles.current)}
      onPointerMove={onPoint}
      onClick={(event) => onChoose(event.metaKey || event.ctrlKey)}
    >
      <span className={styles.picture}>{entry.picture}</span>
      <span className={styles.title}>{entry.title}</span>
      <span className={styles.detail}>{entry.detail}</span>
      {entry.shortcut && <Kbd keys={entry.shortcut} />}
    </div>
  );
}

/** Dán link của app vào ô tìm thì việc duy nhất muốn làm là mở nó. */
function linkEntry(query: string): Entry | null {
  const link = parseLink(query);
  if (!link) return null;
  const { workspace, recent } = useSession.getState();
  const node = link.workspace === workspace?.id ? nodeOf(link.item) : undefined;
  const elsewhere = recent.find(({ id }) => id === link.workspace)?.name ?? '';
  return {
    key: 'link',
    title: node ? t('Mở “{name}”', { name: nameOf(node) }) : t('Mở link này'),
    detail: node ? '' : elsewhere,
    picture: <Link size={14} aria-hidden />,
    run: () => void openLink(query),
  };
}

function find(query: string, items: Entry[], commands: Entry[]): Entry[] {
  const link = linkEntry(query);
  if (link) return [link];
  const onlyCommands = query.startsWith('>');
  const words = query.replace(/^>/, '').trim();
  const pool = onlyCommands ? commands : [...items, ...commands];
  if (!words) return pool.slice(0, SHOWN);
  return pool
    .map((entry) => ({ entry, points: score(words, entry.title, entry.detail) }))
    .filter(({ points }) => points > 0)
    .toSorted((a, b) => b.points - a.points)
    .slice(0, SHOWN)
    .map(({ entry }) => entry);
}

function itemEntries(nodes: Record<string, TreeNode>): Entry[] {
  return Object.values(nodes).map((node) => ({
    key: node.id,
    title: nameOf(node),
    detail: [
      ...pathTo(node.id, nodes)
        .slice(0, -1)
        .map(({ name }) => name),
      node.url,
    ]
      .filter(Boolean)
      .join(' › '),
    picture: <ItemIcon node={node} column />,
    run: (beside) => openItem(node.id, { beside }),
  }));
}

function commandEntries(): Entry[] {
  const commands = contributions('commands')
    .filter((command) => !command.hidden && isUsable(command))
    .map((command) => {
      const Icon = command.icon ?? ChevronRight;
      return {
        key: command.id,
        title: command.title(),
        detail: t('Lệnh'),
        picture: <Icon size={14} aria-hidden />,
        shortcut: shortcutOf(command),
        run: () => void command.run(),
      };
    });
  const pages = contributions('settings').map(({ id, title, icon: Icon }) => ({
    key: `settings.${id}`,
    title: title(),
    detail: t('Cài đặt'),
    picture: <Icon size={14} aria-hidden />,
    run: () => openSettings(id),
  }));
  return [...commands, ...pages];
}
