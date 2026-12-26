import clsx from 'clsx';
import { FileUp, History, SearchX, Trash2, X } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import type { RunEntry } from '@/engine/api';
import { momentOf, useToday } from '@/features/parts/days';
import { Waiting } from '@/features/parts/Waiting';
import { formatNumber, t } from '@/i18n';
import { formatMs } from '@/i18n/units';
import { useTree } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { Badge } from '@/ui/Labels';
import type { MenuEntry } from '@/ui/Menu';
import { EmptyState } from '@/ui/Notice';
import { Checkbox } from '@/ui/Toggle';
import { exportMenu, importRun } from '../files';
import { List, stepTo } from '../List';
import { readList, useRuns } from '../runs';
import { stopRun } from '../start';
import { showRun } from '../tab';
import { badOf, sourceName, stateWords } from '../words';
import { Filters } from './Filters';
import styles from './RunList.module.css';
import { removeRuns } from './remove';
import { ANY, arrange, collectionOf, isAbout } from './table';

interface Props {
  /** Chỉ những lần có đụng tới phần tử này. Thiếu là cả workspace. */
  within?: string;
}

const keyOf = ({ id }: RunEntry) => String(id);

/** Những lần đã chạy: lọc, xếp, mở lại, xuất, xóa. */
export function RunList({ within }: Props) {
  const list = useRuns((runs) => runs.list);
  const nodes = useTree((state) => state.nodes);
  const [wanted, setWanted] = useState(ANY);
  const [picked, setPicked] = useState<ReadonlySet<number>>(new Set());
  const [cursor, setCursor] = useState<string | null>(null);
  const today = useToday();
  useEffect(() => {
    if (!list) void readList().catch(() => {});
  }, [list]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: chuyển request sang collection khác thì danh sách cũng đổi
  const all = useMemo(
    () => (list ?? []).filter((entry) => !within || isAbout(entry, within)),
    [list, within, nodes],
  );
  // biome-ignore lint/correctness/useExhaustiveDependencies: như trên
  const rows = useMemo(() => arrange(all, wanted), [all, wanted, nodes]);
  if (!list) return <Waiting />;
  if (!all.length) {
    return (
      <div className={styles.page}>
        <Nothing />
      </div>
    );
  }

  // Dòng đang bị lọc mất thì không được xóa theo.
  const chosen = rows.filter(({ id }) => picked.has(id)).map(({ id }) => id);
  const at = rows.findIndex((row) => keyOf(row) === cursor);
  const toggle = (id: number, on = !picked.has(id)) => {
    const next = new Set(picked);
    if (on) next.add(id);
    else next.delete(id);
    setPicked(next);
  };
  const remove = async (ids: number[]) => {
    if (ids.length && (await removeRuns(ids))) setPicked(new Set());
  };
  const onKey = (key: string, { shiftKey }: { shiftKey: boolean }) => {
    const row = rows[at];
    if (key === 'Enter' && row) {
      showRun(row.id);
      return true;
    }
    if (key === ' ' && row) {
      toggle(row.id);
      return true;
    }
    if ((key === 'Delete' || key === 'Backspace') && (chosen.length || row)) {
      void remove(chosen.length ? chosen : row ? [row.id] : []);
      return true;
    }
    const next = stepTo(rows, at, key);
    if (!next) return false;
    if (shiftKey && row) setPicked(new Set([...picked, row.id, next.id]));
    setCursor(keyOf(next));
    return true;
  };
  const menu = (row: RunEntry): MenuEntry[] => {
    setCursor(keyOf(row));
    const ids = chosen.includes(row.id) ? chosen : [row.id];
    return [
      { label: t('Xem kết quả'), onSelect: () => showRun(row.id) },
      row.state === 'running'
        ? { label: t('Dừng'), onSelect: () => void stopRun(row.id) }
        : { label: t('Xuất'), items: exportMenu(row) },
      '-',
      {
        label: t('Xóa {count} lần chạy', { count: ids.length }),
        icon: Trash2,
        danger: true,
        onSelect: () => void remove(ids),
      },
    ];
  };

  return (
    <div className={styles.page}>
      <Filters wanted={wanted} onChange={setWanted} list={all} withCollection={!within} />
      {rows.length ? (
        <List
          label={t('Các lần chạy')}
          many
          rows={rows}
          keyOf={keyOf}
          height={44}
          cursor={cursor}
          describe={(entry) => ({
            label: [entry.name, stateWords(entry).label, momentOf(entry.at, today)].join(', '),
            selected: picked.has(entry.id),
            className: picked.has(entry.id) ? styles.picked : undefined,
          })}
          onKey={onKey}
          onPick={(row, { metaKey, shiftKey }) => {
            setCursor(keyOf(row));
            if (metaKey) toggle(row.id);
            else if (shiftKey) {
              const [from, to] = [Math.max(at, 0), rows.indexOf(row)].toSorted((a, b) => a - b);
              setPicked(new Set(rows.slice(from, (to ?? 0) + 1).map(({ id }) => id)));
            } else showRun(row.id);
          }}
          menu={menu}
          className={styles.list}
        >
          {(entry) => (
            <>
              <Checkbox
                label={t('Chọn lần chạy {name}', { name: entry.name })}
                hideLabel
                skipTab
                checked={picked.has(entry.id)}
                onChange={(on) => toggle(entry.id, on)}
              />
              <Entry entry={entry} today={today} inside={within ? null : collectionOf(entry)} />
            </>
          )}
        </List>
      ) : (
        <EmptyState
          icon={SearchX}
          title={t('Không có lần chạy nào khớp')}
          actions={<Button onClick={() => setWanted(ANY)}>{t('Bỏ lọc')}</Button>}
        />
      )}
      {chosen.length > 0 && (
        <div role="toolbar" aria-label={t('Việc với các lần đang chọn')} className={styles.bar}>
          <span className={styles.words}>
            {t('Đang chọn {count} lần chạy', { count: chosen.length })}
          </span>
          <Button size="sm" icon={Trash2} onClick={() => void remove(chosen)}>
            {t('Xóa')}
          </Button>
          <IconButton
            label={t('Bỏ chọn')}
            icon={X}
            size="sm"
            onClick={() => setPicked(new Set())}
          />
        </div>
      )}
    </div>
  );
}

interface EntryProps {
  entry: RunEntry;
  today: number;
  /** Collection chứa thứ đã chạy, khi danh sách có nhiều collection. */
  inside: string | null;
}

function Entry({ entry, today, inside }: EntryProps) {
  const { name, at, counts, elapsed, environmentName, source, state } = entry;
  const { label, tone, icon: Icon } = stateWords(entry);
  const collection = useTree(({ nodes }) => (inside ? nodes[inside]?.name : undefined));
  const bad = badOf(counts);
  const about = [
    momentOf(at, today),
    environmentName,
    collection !== name && collection,
    source !== 'app' && sourceName(source),
  ];
  return (
    <>
      <Icon size={16} role="img" aria-label={label} className={clsx(styles.icon, styles[tone])} />
      <span className={styles.main}>
        <span className={styles.name}>{name}</span>
        <span className={styles.about}>{about.filter(Boolean).join(' · ')}</span>
      </span>
      {state !== 'completed' && <Badge tone={tone}>{label}</Badge>}
      {bad > 0 && (
        <span className={styles.bad}>{t('{count} hỏng', { count: formatNumber(bad) })}</span>
      )}
      <span className={styles.number}>
        {t('{passed}/{total} đạt', {
          passed: formatNumber(counts.passed),
          total: formatNumber(counts.planned),
        })}
      </span>
      <span className={styles.number}>{state !== 'running' && formatMs(elapsed)}</span>
    </>
  );
}

function Nothing() {
  return (
    <EmptyState
      icon={History}
      title={t('Chưa có lần chạy nào')}
      actions={
        <Button icon={FileUp} onClick={() => void importRun()}>
          {t('Mở file kết quả…')}
        </Button>
      }
    >
      {t(
        'Chạy một collection thì kết quả nằm ở đây. File kết quả của app này, Newman và Postman cũng mở xem được.',
      )}
    </EmptyState>
  );
}
