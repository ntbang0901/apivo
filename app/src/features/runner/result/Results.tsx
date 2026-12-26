import { SearchX, Trash2 } from 'lucide-react';
import { type ReactNode, useEffect, useId, useMemo, useRef, useState } from 'react';
import { Group, Panel } from 'react-resizable-panels';
import { call, errorMessage } from '@/engine/client';
import { useLoaded } from '@/features/parts/useLoaded';
import { Waiting } from '@/features/parts/Waiting';
import { sentence, t } from '@/i18n';
import { recall, remember } from '@/state/memory';
import { Divider } from '@/ui/Divider';
import { EmptyState } from '@/ui/Notice';
import { type Loaded, openRun, useRuns } from '../runs';
import { Detail } from './Detail';
import { Filters } from './Filters';
import { changeLook, useLook } from './look';
import { Overview } from './Overview';
import { Progress } from './Progress';
import styles from './Results.module.css';
import { RowList } from './RowList';
import { lapsOf } from './rows';
import { useWide } from './useWide';

/** Kết quả của một lần chạy, đang chạy dở cũng xem được. */
export function Results({ tab, run }: { tab: string; run: number }) {
  const loaded = useRuns(({ opened }) => opened[run]);
  const [problem, setProblem] = useState<string | null>(null);
  const isMissing = loaded === undefined;
  useEffect(() => {
    if (!isMissing) return;
    let isStale = false;
    setProblem(null);
    openRun(run).catch((error) => !isStale && setProblem(errorMessage(error)));
    return () => {
      isStale = true;
    };
  }, [run, isMissing]);
  if (loaded) return <Shown key={run} tab={tab} loaded={loaded} />;
  if (problem) {
    return (
      <EmptyState icon={Trash2} title={t('Không mở được lần chạy này')}>
        {sentence(problem)}
      </EmptyState>
    );
  }
  return <Waiting />;
}

function Shown({ tab, loaded }: { tab: string; loaded: Loaded }) {
  const { entry, items, rows, version } = loaded;
  const { id: run, state } = entry;
  const look = useLook(run);
  const { filter, query, comparison } = look;
  const { value: compared } = useLoaded(
    state === 'running' || state === 'interrupted' ? null : `${run}`,
    () => call('run.compare', { run }),
  );
  useEffect(() => {
    if (compared) changeLook(run, { comparison: compared });
  }, [run, compared]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `rows` lớn lên tại chỗ, `version` mới báo nó đã đổi
  const laps = useMemo(
    () => lapsOf(rows, items, { filter, query, comparison }),
    [rows, version, items, filter, query, comparison],
  );
  const selected = look.selected === null ? undefined : rows[look.selected];
  const list = laps.size ? (
    <RowList tab={tab} loaded={loaded} laps={laps} />
  ) : (
    <Nothing isRunning={state === 'running'} isEmpty={!rows.length} />
  );
  return (
    <>
      <Progress loaded={loaded} />
      <Filters loaded={loaded} />
      <Halves
        list={list}
        detail={
          selected ? (
            <Detail tab={tab} loaded={loaded} row={selected} />
          ) : (
            <Overview loaded={loaded} />
          )
        }
      />
    </>
  );
}

function Nothing({ isRunning, isEmpty }: { isRunning: boolean; isEmpty: boolean }) {
  if (!isEmpty) return <EmptyState icon={SearchX} title={t('Không có dòng nào khớp')} />;
  return (
    <EmptyState
      title={isRunning ? t('Đang chờ request đầu tiên…') : t('Lần này chưa chạy được request nào')}
    />
  );
}

const SHARE = 'size run list share';

function Halves({ list, detail }: { list: ReactNode; detail: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  const isWide = useWide(box, 760);
  const [share] = useState(() => recall(SHARE, 45, 'app'));
  // Nhiều tab cùng nằm trong trang, nên mỗi tab phải có ID riêng cho hai khung của nó.
  const own = useId();
  const [first, second] = [`${own}list`, `${own}detail`];
  return (
    <div ref={box} className={styles.halves}>
      <Group
        key={String(isWide)}
        orientation={isWide ? 'horizontal' : 'vertical'}
        defaultLayout={{ [first]: share, [second]: 100 - share }}
        onLayoutChanged={(layout) => remember(SHARE, layout[first], 'app')}
      >
        <Panel id={first} minSize={isWide ? 280 : 120} className={styles.half}>
          {list}
        </Panel>
        <Divider label={t('Đổi cỡ danh sách và chi tiết')} />
        <Panel id={second} minSize={isWide ? 300 : 140} className={styles.half}>
          {detail}
        </Panel>
      </Group>
    </div>
  );
}
