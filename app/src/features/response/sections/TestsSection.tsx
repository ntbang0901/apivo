import { useVirtualizer, type VirtualItem } from '@tanstack/react-virtual';
import { FlaskConical, RotateCcw } from 'lucide-react';
import { useCallback, useEffect, useRef, useState } from 'react';
import type { TestState, TestView } from '@/engine/api';
import { addChecks, blankCheck, checksFromResponse, showChecks } from '@/features/parts/checks';
import { showScript } from '@/features/parts/scriptPlace';
import { snippetsFor } from '@/features/parts/snippets';
import { t } from '@/i18n';
import { fold } from '@/search/match';
import { docOf, editDoc } from '@/state/docs';
import { useHeld, useHeldScroll } from '@/state/held';
import { requestOf, useSends } from '@/state/send';
import { Button } from '@/ui/Button';
import { EmptyState } from '@/ui/Notice';
import { SearchField } from '@/ui/TextField';
import { Segmented } from '@/ui/Toggle';
import { Tooltip } from '@/ui/Tooltip';
import { retestNote, useRetest } from '../retest';
import { ScriptError, TestRow } from './TestRow';
import styles from './TestsSection.module.css';

type Filter = TestState | 'all';
const STATES: TestState[] = ['failed', 'skipped', 'passed'];
/** Chiều cao một dòng không có lời nhắn. */
const ROW = 29;
const UNMEASURED: VirtualItem[] = [];

/** `3/4` là ba phép kiểm tra đạt trong bốn. Có thêm chữ khi script bị lỗi. */
export function useTestMark(id: string): string | boolean {
  return useSends((state) => {
    const report = state.reports[id];
    if (!report) return false;
    const { tests, scriptErrors } = report;
    const passed = tests.filter((test) => test.state === 'passed').length;
    const marks = [
      tests.length > 0 && `${passed}/${tests.length}`,
      // Mọi phép đều đạt mà script gãy giữa chừng thì những phép sau đó chưa hề chạy.
      scriptErrors.length > 0 && t('lỗi script'),
    ];
    return marks.filter(Boolean).join(', ') || false;
  });
}

/** Có phép kiểm tra hỏng, hay script gãy giữa chừng. */
export const useTestFailing = (id: string): boolean =>
  useSends((state) => {
    const report = state.reports[id];
    if (!report) return false;
    return report.scriptErrors.length > 0 || report.tests.some((test) => test.state === 'failed');
  });

export function TestsSection({ id }: { id: string }) {
  const report = useSends((state) => state.reports[id]);
  const [wanted, setWanted] = useHeld<Filter>(`tests state ${id}`, 'all');
  const [query, setQuery] = useHeld(`tests query ${id}`, '');
  // Danh sách đợi có khung cuộn mới dựng: dựng trước thì lúc gắn vào nó đưa khung về đầu.
  const [page, setPage] = useState<HTMLDivElement | null>(null);
  const scroll = useHeldScroll(`tests ${id}`);
  const attach = useCallback(
    (box: HTMLDivElement | null) => {
      setPage(box);
      return scroll(box);
    },
    [scroll],
  );
  if (!report) return null;
  const { tests, scriptErrors } = report;
  if (!tests.length && !scriptErrors.length) return <Nothing id={id} />;
  const count = (state: TestState) => tests.filter((test) => test.state === state).length;
  const names: Record<TestState, string> = {
    failed: t('Hỏng'),
    passed: t('Đạt'),
    skipped: t('Bỏ qua'),
  };
  const words = fold(query.trim());
  const shown = tests.filter(
    ({ state, name }) => (wanted === 'all' || state === wanted) && fold(name).includes(words),
  );
  return (
    <div ref={attach} className={styles.page}>
      {scriptErrors.map((problem, index) => (
        <ScriptError key={index} id={id} problem={problem} />
      ))}
      {tests.length > 0 && (
        <div className={styles.tools}>
          <Segmented
            label={t('Lọc phép kiểm tra')}
            value={wanted}
            options={[
              { value: 'all' as Filter, label: `${t('Tất cả')} ${tests.length}` },
              ...STATES.map((state) => ({
                value: state,
                label: `${names[state]} ${count(state)}`,
              })),
            ]}
            onChange={setWanted}
          />
          <SearchField
            label={t('Tìm theo tên')}
            value={query}
            onChange={setQuery}
            className={styles.search}
          />
          <Retest id={id} />
        </div>
      )}
      {!tests.length && (
        <div className={styles.tools}>
          <Retest id={id} />
        </div>
      )}
      {page && <Rows id={id} tests={shown} names={names} scroll={page} />}
      {tests.length > 0 && !shown.length && (
        <EmptyState title={t('Không có phép kiểm tra nào khớp')} />
      )}
    </div>
  );
}

interface RowsProps {
  id: string;
  tests: TestView[];
  names: Record<TestState, string>;
  scroll: HTMLDivElement;
}

/** Script chạy vòng lặp có thể sinh ra hàng nghìn phép, nên chỉ vẽ những dòng gần chỗ đang xem. */
function Rows({ id, tests, names, scroll }: RowsProps) {
  const list = useRef<HTMLUListElement>(null);
  // Dòng có lời nhắn cao hơn hẳn. Phải biết trước chúng cao bao nhiêu thì mới về đúng chỗ đang cuộn.
  const [sizes, keepSizes] = useHeld(`tests sizes ${id}`, UNMEASURED);
  const rows = useVirtualizer({
    count: tests.length,
    getScrollElement: () => scroll,
    estimateSize: () => ROW,
    scrollMargin: list.current?.offsetTop ?? 0,
    overscan: 12,
    measureElement: (row) => row.getBoundingClientRect().height || ROW,
    initialMeasurementsCache: sizes,
  });
  useEffect(() => () => keepSizes(rows.takeSnapshot()), [rows, keepSizes]);
  const shown = rows.getVirtualItems();
  const before = (shown[0]?.start ?? 0) - (shown[0] ? rows.options.scrollMargin : 0);
  return (
    <ul
      ref={list}
      className={styles.list}
      style={{ height: rows.getTotalSize(), paddingTop: before }}
    >
      {shown.map(({ index, key }) => {
        const test = tests[index];
        return (
          test && (
            <TestRow
              key={key}
              ref={rows.measureElement}
              index={index}
              count={tests.length}
              id={id}
              test={test}
              label={names[test.state]}
            />
          )
        );
      })}
    </ul>
  );
}

function Retest({ id, size = 'sm' }: { id: string; size?: 'sm' | 'md' }) {
  const { can, busy, run } = useRetest(id);
  if (!can) return null;
  return (
    <Tooltip content={retestNote()}>
      <Button size={size} icon={RotateCcw} busy={busy} onClick={run}>
        {t('Chạy lại test')}
      </Button>
    </Tooltip>
  );
}

/** Thêm dòng "mã trạng thái" theo response đang xem, rồi mở bảng để sửa tiếp. */
async function addRow(id: string): Promise<void> {
  const status = useSends.getState().reports[id]?.response?.status ?? 200;
  await addChecks(id, [blankCheck({ value: String(status) })]);
  showChecks(requestOf(id));
}

function Nothing({ id }: { id: string }) {
  const hasResponse = useSends((state) => Boolean(state.reports[id]?.response));
  const script = { owner: id, phase: 'afterResponse' } as const;
  const insert = () => {
    const code = snippetsFor('afterResponse')[0]?.snippets[0]?.code ?? '';
    const doc = docOf(id)?.doc;
    if (doc?.kind !== 'request') return;
    const before = doc.scripts.afterResponse.trimEnd();
    const afterResponse = before ? `${before}\n\n${code}` : code;
    editDoc<'request'>(id, { scripts: { ...doc.scripts, afterResponse } });
    showScript(id, { ...script, line: before ? before.split('\n').length + 2 : 1 });
  };
  return (
    <EmptyState
      icon={FlaskConical}
      title={t('Chưa có phép kiểm tra nào')}
      actions={
        <>
          <Button variant="primary" onClick={() => void addRow(id)}>
            {t('Thêm kiểm tra')}
          </Button>
          {hasResponse && (
            <Button onClick={() => void checksFromResponse(id)}>
              {t('Tạo kiểm tra từ response')}
            </Button>
          )}
          <Button variant="ghost" onClick={insert}>
            {t('Viết bằng script')}
          </Button>
          <Retest id={id} size="md" />
        </>
      }
    >
      {t(
        'Thêm một dòng vào bảng Kiểm tra của request, hoặc viết pm.test trong script Sau khi nhận. Gửi lại hoặc bấm Chạy lại test để xem kết quả.',
      )}
    </EmptyState>
  );
}
