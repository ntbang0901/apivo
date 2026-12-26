import clsx from 'clsx';
import { ChevronRight, Copy, Folder, FolderOpen, RotateCw } from 'lucide-react';
import { useMemo } from 'react';
import type { RunItemInfo, RunRow } from '@/engine/api';
import { formatNumber, t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { openItem } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { copyText } from '@/ui/copy';
import { Badge, MethodLabel, StatusBadge } from '@/ui/Labels';
import type { MenuEntry } from '@/ui/Menu';
import { List, stepTo } from '../List';
import type { Loaded } from '../runs';
import { canRunAgain, runAgain } from '../start';
import { outcomeWords, problemText, roughMs } from '../words';
import { changeLook, select, useLook } from './look';
import styles from './RowList.module.css';
import { type Line, type lapsOf, linesOf, openByDefault } from './rows';

interface Props {
  tab: string;
  loaded: Loaded;
  laps: ReturnType<typeof lapsOf>;
}

const keyOf = ({ key }: Line) => key;

/** Các request đã chạy, gom theo vòng rồi theo folder. */
export function RowList({ tab, loaded, laps }: Props) {
  const { entry, items, setup } = loaded;
  const run = entry.id;
  const { cursor, selected, laps: chosen } = useLook(run);
  const lines = useMemo(() => {
    const isOpen = openByDefault(laps);
    return linesOf(laps, items, setup.iterations > 1, (lap) => chosen[lap] ?? isOpen(lap));
  }, [laps, items, setup.iterations, chosen]);

  const toggle = (iteration: number, open: boolean) =>
    changeLook(run, { laps: { ...chosen, [iteration]: open } });
  const goTo = (line: Line) =>
    line.type === 'row' ? select(run, line.row) : changeLook(run, { cursor: line.key });

  const onKey = (key: string) => {
    const at = lines.findIndex((line) => line.key === cursor);
    const line = lines[at];
    if (line?.type === 'lap') {
      const wanted = { Enter: !line.open, ' ': !line.open, ArrowRight: true, ArrowLeft: false }[
        key
      ];
      if (wanted !== undefined) {
        toggle(line.iteration, wanted);
        return true;
      }
    }
    if (line?.type === 'row' && key === 'Enter') {
      openRequest(items, line.row);
      return true;
    }
    if (key.toLowerCase() === 'r' && line?.type === 'row' && canRunAgain(loaded)) {
      void runAgain(tab, loaded, [line.row]);
      return true;
    }
    if (key === 'Escape' && selected !== null) {
      changeLook(run, { selected: null });
      return true;
    }
    let next = stepTo(lines, at, key);
    // Tên folder chỉ để đọc, nên con trỏ đi qua nó.
    if (next?.type === 'folder') next = stepTo(lines, lines.indexOf(next), key);
    if (next) goTo(next);
    return next !== null;
  };

  const menu = (line: Line): MenuEntry[] => {
    if (line.type === 'folder') return [];
    if (line.type === 'lap') {
      return [
        {
          label: line.open ? t('Gập vòng này') : t('Mở vòng này'),
          onSelect: () => toggle(line.iteration, !line.open),
        },
        { label: t('Mở mọi vòng'), onSelect: () => changeLook(run, { laps: allLaps(laps, true) }) },
        {
          label: t('Gập mọi vòng'),
          onSelect: () => changeLook(run, { laps: allLaps(laps, false) }),
        },
        '-',
        canRunAgain(loaded) && {
          label: t('Chạy lại vòng này'),
          icon: RotateCw,
          onSelect: () => void runAgain(tab, loaded, laps.get(line.iteration)?.rows ?? []),
        },
      ];
    }
    return rowMenu(tab, loaded, line.row);
  };

  return (
    <List
      label={t('Kết quả từng request')}
      className={styles.list}
      rows={lines}
      keyOf={keyOf}
      cursor={cursor}
      describe={(line) => ({
        label: wordsOf(line, items),
        selected: line.type === 'row' && line.row.seq === selected,
        className: clsx(
          line.type === 'lap' && styles.lap,
          line.type === 'folder' && styles.folder,
          line.type === 'row' && line.inside && styles.inside,
          line.type === 'row' && line.row.seq === selected && styles.selected,
        ),
      })}
      onKey={onKey}
      onPick={(line) => {
        if (line.type === 'lap') toggle(line.iteration, !line.open);
        goTo(line);
      }}
      onOpen={(line) => line.type === 'row' && openRequest(items, line.row)}
      menu={menu}
    >
      {(line) => {
        if (line.type === 'lap') return <Lap line={line} />;
        if (line.type === 'folder') {
          return (
            <>
              <Folder size={13} aria-hidden className={styles.icon} />
              <span className={styles.name}>{line.name}</span>
            </>
          );
        }
        return <Row row={line.row} item={items[line.row.item]} />;
      }}
    </List>
  );
}

const allLaps = (laps: Props['laps'], open: boolean) =>
  Object.fromEntries([...laps.keys()].map((lap) => [lap, open]));

export function openRequest(items: RunItemInfo[], { item }: RunRow): void {
  const node = nodeOf(items[item]?.id);
  if (node) openItem(node.id);
}

export function rowMenu(tab: string, loaded: Loaded, row: RunRow): MenuEntry[] {
  const node = nodeOf(loaded.items[row.item]?.id);
  return [
    node && {
      label: t('Mở request'),
      icon: FolderOpen,
      onSelect: () => openItem(node.id),
    },
    canRunAgain(loaded) && {
      label: t('Chạy lại dòng này'),
      icon: RotateCw,
      shortcut: 'R',
      onSelect: () => void runAgain(tab, loaded, [row]),
    },
    row.problem !== null && {
      label: t('Chép lỗi'),
      icon: Copy,
      onSelect: () => void copyText(row.problem ?? ''),
    },
  ];
}

function wordsOf(line: Line, items: RunItemInfo[]): string {
  if (line.type === 'folder') return line.name;
  if (line.type === 'lap') return lapName(line);
  const { item, outcome, status, problem } = line.row;
  return [outcomeWords(outcome).label, items[item]?.name, status, problem]
    .filter(Boolean)
    .join(', ');
}

const lapName = ({ iteration }: { iteration: number }) =>
  t('Vòng {number}', { number: iteration + 1 });

function Lap({ line }: { line: Extract<Line, { type: 'lap' }> }) {
  return (
    <>
      <ChevronRight
        size={13}
        aria-hidden
        className={clsx(styles.arrow, line.open && styles.open)}
      />
      <span className={styles.name}>{lapName(line)}</span>
      {line.bad > 0 && (
        <span className={styles.bad}>{t('{count} hỏng', { count: formatNumber(line.bad) })}</span>
      )}
      <span className={styles.fact}>
        {t('{count} request', { count: formatNumber(line.count) })}
      </span>
    </>
  );
}

function Row({ row, item }: { row: RunRow; item: RunItemInfo | undefined }) {
  const { outcome, status, elapsed, size, passed, tests, attempt, problem, warnings } = row;
  const { icon: Icon, label, tone } = outcomeWords(outcome);
  return (
    <>
      <Icon size={14} role="img" aria-label={label} className={clsx(styles.icon, styles[tone])} />
      <MethodLabel method={item?.method ?? 'GET'} short column />
      <span className={styles.title}>
        <span className={styles.own}>{item?.name}</span>
        {problem && <span className={styles.problem}>{problemText(row)}</span>}
      </span>
      {attempt > 1 && (
        <Badge tone="warn" title={t('Phải gửi {count} lần', { count: attempt })}>
          {t('lần {count}', { count: attempt })}
        </Badge>
      )}
      {warnings > 0 && (
        <Badge tone="warn" title={t('{count} cảnh báo', { count: warnings })}>
          !
        </Badge>
      )}
      {tests > 0 && (
        <span
          className={clsx(styles.tests, passed < tests && styles.error)}
          title={t('{passed} trong {total} phép kiểm tra đạt', { passed, total: tests })}
        >
          {passed}/{tests}
        </span>
      )}
      {status !== null && <StatusBadge status={status} />}
      <span className={styles.time}>{status === null ? '' : roughMs(elapsed)}</span>
      <span className={styles.size}>{status === null ? '' : formatBytes(size)}</span>
    </>
  );
}
