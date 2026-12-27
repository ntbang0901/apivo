import { FileClock } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import type { LogEntry, SyncState, TrashItem } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { formatDate, t } from '@/i18n';
import { formatAgo } from '@/i18n/ago';
import { showArea } from '@/shell/areas';
import { runCommand } from '@/shell/registry';
import { onEngine } from '@/state/events';
import { openItem } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { namedOr } from '@/ui/ItemName';
import { Entry, Section, useListed } from './parts';
import styles from './sync.module.css';

function lineOf({ what, name }: LogEntry): string {
  const named = { name: namedOr(name) };
  const count = Number(name);
  const lines: Record<string, () => string> = {
    added: () => t('Nhận thêm {name}', named),
    updated: () => t('{name} được sửa', named),
    moved: () => t('{name} đổi chỗ', named),
    removed: () => t('{name} bị xóa', named),
    unseen: () => t('Không còn được xem {name}', named),
    restored: () => t('Đưa về lại {name}', named),
    sent: () => t('Gửi {count} thay đổi', { count }),
    revived: () => t('Đưa về lại {count} mục vì bên kia còn cần', { count }),
    placeLost: () => t('{count} lần chuyển chỗ theo bản trên server', { count }),
  };
  return lines[what]?.() ?? name;
}

/** Thứ đồng bộ đã cất vào thùng rác, còn lấy lại được. */
function useRemoved(state: SyncState): TrashItem[] {
  const [list, setList] = useState<TrashItem[]>([]);
  const read = useCallback(() => {
    call('trash.list')
      .then((found) => setList(found.filter(({ reason }) => reason !== null)))
      .catch(() => {});
  }, []);
  const { syncedAt } = state;
  // biome-ignore lint/correctness/useExhaustiveDependencies: `syncedAt` chỉ để biết lúc đọc lại
  useEffect(() => {
    read();
    return onEngine('trashChanged', read);
  }, [read, syncedAt]);
  return list;
}

/** Việc ngược lại của một dòng, khi có. */
function Reverse({ entry, removed }: { entry: LogEntry; removed: TrashItem[] }) {
  const { what, item } = entry;
  const name = namedOr(entry.name);
  const thrown = removed.find((one) => one.item === item);
  if ((what === 'removed' || what === 'unseen') && thrown) {
    const restore = () =>
      attempt(t('Chưa lấy lại được'), () => call('trash.restore', { id: thrown.id }));
    return (
      <Button
        size="sm"
        variant="ghost"
        aria-label={t('Lấy lại {name}', { name })}
        onClick={() => void restore()}
      >
        {t('Lấy lại')}
      </Button>
    );
  }
  if ((what !== 'updated' && what !== 'moved') || !nodeOf(item)) return null;
  return (
    <IconButton
      size="sm"
      icon={FileClock}
      label={t('Xem lịch sử thay đổi của {name}', { name })}
      onClick={() => {
        openItem(item);
        showArea('sidePanel', 'changes');
      }}
    />
  );
}

const readLog = () => call('sync.log', {});

export function Activity({ state }: { state: SyncState }) {
  const list = useListed<LogEntry>(state, readLog);
  const removed = useRemoved(state);
  if (!list.length) return null;
  const hasTrash = list.some(({ what }) => what === 'removed' || what === 'unseen');
  const shown = list.slice(0, 40);
  // Mỗi mục chỉ có một nút, ở dòng mới nhất của nó.
  const latest = new Set(
    shown.filter((entry, at) => shown.findIndex(({ item }) => item === entry.item) === at),
  );
  return (
    <Section title={t('Vừa rồi')}>
      <ul className={styles.list}>
        {shown.map((entry) => (
          <li
            key={entry.id}
            className={styles.line}
            title={formatDate(entry.at, { dateStyle: 'medium', timeStyle: 'short' })}
          >
            <Entry
              item={entry.item}
              title={lineOf(entry)}
              detail={[entry.by, formatAgo(entry.at)].filter(Boolean).join(' · ')}
            />
            {latest.has(entry) && <Reverse entry={entry} removed={removed} />}
          </li>
        ))}
      </ul>
      {hasTrash && (
        <Button size="sm" variant="ghost" onClick={() => runCommand('trash.open')}>
          {t('Xem thứ đã xóa trong thùng rác')}
        </Button>
      )}
    </Section>
  );
}
