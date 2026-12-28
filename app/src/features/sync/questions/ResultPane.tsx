import { useEffect, useMemo, useRef, useState } from 'react';
import { type CompareHandle, CompareView } from '@/editor/CompareView';
import type { QuestionView } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import styles from './questions.module.css';
import { otherName } from './words';

interface Props {
  question: QuestionView;
  picks: string[];
  reveal: boolean;
  onReset: () => void;
}

/** Dòng đầu tiên mà `next` khác `before`, đếm từ 1. */
function changedLine(before: string, next: string): number {
  const old = before.split('\n');
  const at = next.split('\n').findIndex((line, index) => line !== old[index]);
  return Math.max(at, 0) + 1;
}

/** Nội dung sẽ có nếu dùng những lựa chọn hiện tại. */
export function ResultPane({ question, picks, reveal, onReset }: Props) {
  const { id, current, other, spots } = question;
  const [mixed, setMixed] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const chosen = picks.join('\n');
  // Trong lúc chờ thì giữ bản cũ trên màn hình, khung không nháy trống sau mỗi lần chọn.
  // biome-ignore lint/correctness/useExhaustiveDependencies: hai bản đổi thì kết quả ghép cũng đổi
  useEffect(() => {
    if (!chosen) {
      setMixed(null);
      setProblem(null);
      return;
    }
    let stale = false;
    call('sync.mixed', { question: id, other: chosen.split('\n'), reveal })
      .then(({ text }) => {
        if (stale) return;
        setMixed(text);
        setProblem(null);
      })
      .catch((error) => !stale && setProblem(errorMessage(error)));
    return () => {
      stale = true;
    };
  }, [id, chosen, reveal, current, other]);
  const left = useMemo(() => ({ title: t('Current version'), text: current }), [current]);
  // Chọn một chỗ nằm sâu trong file thì khung cuộn tới đúng chỗ vừa đổi.
  const view = useRef<CompareHandle>(null);
  const before = useRef(current);
  useEffect(() => {
    if (mixed !== null) view.current?.bring(changedLine(before.current, mixed));
    before.current = mixed ?? current;
  }, [mixed, current]);
  const right = useMemo(() => ({ title: t('Merge result'), text: mixed ?? '' }), [mixed]);
  return (
    <section className={styles.result} aria-label={t('Merge result')}>
      <header className={styles.resultHead}>
        <h3 className={styles.spotTitle}>{t('Merge result')}</h3>
        <span className={styles.count} role="status">
          {t('{version}: {picked} of {count}', {
            picked: picks.length,
            count: spots.length,
            version: otherName(question),
          })}
        </span>
        <Button size="sm" variant="ghost" disabled={!picks.length} onClick={onReset}>
          {t('Reset')}
        </Button>
      </header>
      {problem ? (
        <p className={styles.same} role="alert">
          {problem}
        </p>
      ) : mixed === null ? (
        <p className={styles.same}>
          {t('Same as the current version. Choose the other version above to see the change here.')}
        </p>
      ) : (
        <CompareView ref={view} bare layout="lines" left={left} right={right} />
      )}
    </section>
  );
}
