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

/** The first line where `next` differs from `before`, counted from 1. */
function changedLine(before: string, next: string): number {
  const old = before.split('\n');
  const at = next.split('\n').findIndex((line, index) => line !== old[index]);
  return Math.max(at, 0) + 1;
}

/** The content if the current choices are used. */
export function ResultPane({ question, picks, reveal, onReset }: Props) {
  const { id, current, other, spots } = question;
  const [mixed, setMixed] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const chosen = picks.join('\n');
  // While waiting keep the old version on screen, so the pane does not flash after each choice.
  // biome-ignore lint/correctness/useExhaustiveDependencies: when the two versions change the merge result does too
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
  // Choosing a place deep in the file scrolls the pane to what just changed.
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
