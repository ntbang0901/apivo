import clsx from 'clsx';
import { Check, CircleSlash, FlaskConical, X } from 'lucide-react';
import { useState } from 'react';
import type { ScriptProblem, TestState, TestView } from '@/engine/api';
import { t } from '@/i18n';
import { showSection } from '@/state/sections';
import { useSends } from '@/state/send';
import { Button } from '@/ui/Button';
import { Banner, EmptyState } from '@/ui/Notice';
import { Segmented } from '@/ui/Toggle';
import styles from './TestsSection.module.css';

const ICONS = { passed: Check, failed: X, skipped: CircleSlash };
const STATES: TestState[] = ['failed', 'passed', 'skipped'];

/** `3/4` là ba phép kiểm tra đạt trong bốn. */
export function useTestMark(id: string): string | boolean {
  return useSends((state) => {
    const report = state.reports[id];
    if (!report) return false;
    const { tests, scriptErrors } = report;
    if (!tests.length) return scriptErrors.length > 0;
    return `${tests.filter((test) => test.state === 'passed').length}/${tests.length}`;
  });
}

export function TestsSection({ id }: { id: string }) {
  const report = useSends((state) => state.reports[id]);
  const [wanted, setWanted] = useState<TestState | 'all'>('all');
  if (!report) return null;
  const { tests, scriptErrors } = report;
  if (!tests.length && !scriptErrors.length) {
    return (
      <EmptyState
        icon={FlaskConical}
        title={t('Chưa có phép kiểm tra nào')}
        actions={
          <Button onClick={() => showSection('request', id, 'scripts')}>{t('Mở Scripts')}</Button>
        }
      >
        {t('Viết ở mục Scripts, phần Sau khi nhận. Có sẵn mẫu để chèn.')}
      </EmptyState>
    );
  }
  const count = (state: TestState) => tests.filter((test) => test.state === state).length;
  const names: Record<TestState, string> = {
    failed: t('Hỏng'),
    passed: t('Đạt'),
    skipped: t('Bỏ qua'),
  };
  const present = STATES.filter((state) => count(state) > 0);
  const filter = present.includes(wanted as TestState) ? wanted : 'all';
  const shown = tests.filter(({ state }) => filter === 'all' || state === filter);
  return (
    <div className={styles.page}>
      {scriptErrors.map((problem) => (
        <Problem key={`${problem.owner} ${problem.phase} ${problem.message}`} problem={problem} />
      ))}
      {present.length > 1 && (
        <div className={styles.filter}>
          <Segmented<TestState | 'all'>
            size="sm"
            label={t('Lọc phép kiểm tra')}
            value={filter}
            options={[
              { value: 'all', label: `${t('Tất cả')} ${tests.length}` },
              ...present.map((state) => ({
                value: state,
                label: `${names[state]} ${count(state)}`,
              })),
            ]}
            onChange={setWanted}
          />
        </div>
      )}
      <ul className={styles.list}>
        {shown.map((test, index) => (
          <Row key={index} test={test} label={names[test.state]} />
        ))}
      </ul>
    </div>
  );
}

function Row({ test, label }: { test: TestView; label: string }) {
  const Icon = ICONS[test.state];
  return (
    <li className={styles.row}>
      <Icon size={14} aria-label={label} className={clsx(styles.icon, styles[test.state])} />
      <div className="selectable">
        <div>{test.name}</div>
        {test.message && <div className={styles.message}>{test.message}</div>}
      </div>
      <span className={styles.owner}>{test.owner}</span>
    </li>
  );
}

function Problem({ problem }: { problem: ScriptProblem }) {
  const { phase, owner, name, message, stack } = problem;
  return (
    <Banner kind="error">
      <div>
        {phase === 'beforeRequest'
          ? t('Script trước khi gửi của {owner} bị lỗi', { owner })
          : t('Script sau khi nhận của {owner} bị lỗi', { owner })}
      </div>
      <div className={clsx(styles.message, 'selectable')}>
        {name}: {message}
        {stack && <pre className={styles.stack}>{stack}</pre>}
      </div>
    </Banner>
  );
}
