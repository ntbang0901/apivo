import { FlaskConical, RotateCcw } from 'lucide-react';
import { useState } from 'react';
import type { TestState } from '@/engine/api';
import { showScript } from '@/features/parts/scriptPlace';
import { snippetsFor } from '@/features/parts/snippets';
import { t } from '@/i18n';
import { fold } from '@/search/match';
import { docOf, editDoc } from '@/state/docs';
import { useSends } from '@/state/send';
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

export function TestsSection({ id }: { id: string }) {
  const report = useSends((state) => state.reports[id]);
  const [wanted, setWanted] = useState<Filter>('all');
  const [query, setQuery] = useState('');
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
    <div className={styles.page}>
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
      <ul className={styles.list}>
        {shown.map((test, index) => (
          <TestRow key={index} id={id} test={test} label={names[test.state]} />
        ))}
      </ul>
      {tests.length > 0 && !shown.length && (
        <EmptyState title={t('Không có phép kiểm tra nào khớp')} />
      )}
    </div>
  );
}

function Retest({ id }: { id: string }) {
  const { can, busy, run } = useRetest(id);
  if (!can) return null;
  return (
    <Tooltip content={retestNote()}>
      <Button size="sm" icon={RotateCcw} busy={busy} onClick={run}>
        {t('Chạy lại test')}
      </Button>
    </Tooltip>
  );
}

function Nothing({ id }: { id: string }) {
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
          <Button variant="primary" onClick={insert}>
            {t('Chèn phép kiểm tra đầu tiên')}
          </Button>
          <Button onClick={() => showScript(id, { ...script, line: null })}>
            {t('Mở Scripts')}
          </Button>
          <Retest id={id} />
        </>
      }
    >
      {t(
        'Mỗi phép là một lần gọi pm.test trong script Sau khi nhận. Gửi lại hoặc bấm Chạy lại test để xem kết quả.',
      )}
    </EmptyState>
  );
}
