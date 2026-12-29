import clsx from 'clsx';
import { Folder, RotateCw } from 'lucide-react';
import { useMemo } from 'react';
import type { RunItemInfo } from '@/engine/api';
import { t } from '@/i18n';
import { namedOr } from '@/ui/ItemName';
import type { MenuEntry } from '@/ui/Menu';
import { resultList } from '../aim';
import { List, stepTo } from '../List';
import type { Loaded } from '../runs';
import { canRunAgain, runAgain } from '../start';
import { outcomeWords } from '../words';
import { changeLook, select, useLook } from './look';
import { Lap, lapName, Row } from './Row';
import styles from './RowList.module.css';
import { openRequest, rowMenu } from './rowActions';
import { type Line, type lapsOf, linesOf, openByDefault } from './rows';

interface Props {
  tab: string;
  loaded: Loaded;
  laps: ReturnType<typeof lapsOf>;
}

const keyOf = ({ key }: Line) => key;

/** The requests that ran, grouped by iteration and then folder. */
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

  const onKey = (key: string, { repeat }: { repeat: boolean }) => {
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
      // Holding the key is still just one run.
      if (!repeat) void runAgain(tab, loaded, [line.row]);
      return true;
    }
    if (key === 'Escape' && selected !== null) {
      changeLook(run, { selected: null });
      return true;
    }
    let next = stepTo(lines, at, key);
    // Folder names are read only, so the cursor passes over them.
    if (next?.type === 'folder') next = stepTo(lines, lines.indexOf(next), key);
    if (next) goTo(next);
    return next !== null;
  };

  const menu = (line: Line): MenuEntry[] => {
    if (line.type === 'folder') return [];
    if (line.type === 'lap') {
      return [
        {
          label: line.open ? t('Collapse this iteration') : t('Expand this iteration'),
          onSelect: () => toggle(line.iteration, !line.open),
        },
        {
          label: t('Expand all iterations'),
          onSelect: () => changeLook(run, { laps: allLaps(laps, true) }),
        },
        {
          label: t('Collapse all iterations'),
          onSelect: () => changeLook(run, { laps: allLaps(laps, false) }),
        },
        '-',
        canRunAgain(loaded) && {
          label: t('Rerun this iteration'),
          icon: RotateCw,
          onSelect: () => void runAgain(tab, loaded, laps.get(line.iteration)?.rows ?? []),
        },
      ];
    }
    return rowMenu(tab, loaded, line.row);
  };

  return (
    <List
      label={t('Results by request')}
      className={styles.list}
      rows={lines}
      keyOf={keyOf}
      cursor={cursor}
      aim={resultList(run)}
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

function wordsOf(line: Line, items: RunItemInfo[]): string {
  if (line.type === 'folder') return line.name;
  if (line.type === 'lap') return lapName(line);
  const { item, outcome, status, problem } = line.row;
  return [outcomeWords(outcome).label, namedOr(items[item]?.name), status, problem]
    .filter(Boolean)
    .join(', ');
}
