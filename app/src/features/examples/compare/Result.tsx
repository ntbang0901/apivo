import { ArrowDown, ArrowUp, CircleCheck, Columns2, Rows2 } from 'lucide-react';
import { useMemo, useRef, useState } from 'react';
import type { CompareHandle, CompareLayout } from '@/editor/CompareView';
import type { ComparedAnswers } from '@/engine/api';
import { t } from '@/i18n';
import { useMemory } from '@/state/memory';
import { IconButton } from '@/ui/Button';
import { SectionTabs } from '@/ui/SectionTabs';
import { Segmented } from '@/ui/Toggle';
import { BodyView } from './BodyView';
import styles from './compare.module.css';
import { DifferenceList } from './DifferenceList';
import { type Difference, differencesOf } from './differences';
import { HeadersView } from './HeadersView';

interface ResultProps {
  answers: ComparedAnswers;
  titles: [left: string, right: string];
  /** Đang so lại, những gì hiện ra là của lần so trước. */
  isBusy: boolean;
  onIgnore: (place: string) => void;
}

/** Bên trái là những chỗ khác nhau, bên phải là hai bản đặt cạnh nhau. */
export function Result({ answers, titles: [left, right], isBusy, onIgnore }: ResultProps) {
  const [layout, setLayout] = useMemory<CompareLayout>('compare layout', 'columns', 'app');
  const [section, setSection] = useState('body');
  const [wanted, setWanted] = useState<{ name: string } | null>(null);
  const view = useRef<CompareHandle | null>(null);
  const list = useMemo(() => differencesOf(answers), [answers]);
  const { texts, headers, masked, bodyCount } = answers;
  const sides = useMemo(
    () =>
      texts && {
        left: { title: left, text: texts.left, skipped: texts.leftSkipped },
        right: { title: right, text: texts.right, skipped: texts.rightSkipped },
      },
    [texts, left, right],
  );
  const open = ({ target }: Difference) => {
    if (target.type === 'status') return;
    if (target.type === 'header') {
      setSection('headers');
      setWanted({ name: target.name });
      return;
    }
    setSection('body');
    // Khung body có thể đang nằm sau mục khác, phải đợi nó hiện ra.
    requestAnimationFrame(() => view.current?.goTo(target.left, target.right));
  };
  const canStep = section === 'body' && sides !== null && bodyCount > 0;
  return (
    <div className={styles.result} aria-busy={isBusy}>
      <aside className={styles.side}>
        <Verdict answers={answers} />
        {masked && (
          <p className={styles.note}>
            {t('Có chỗ bị che thành ****, nên không biết hai bên có khác nhau ở đó không.')}
          </p>
        )}
        {list.length > 0 && (
          <DifferenceList list={list} count={answers.count} onOpen={open} onIgnore={onIgnore} />
        )}
      </aside>
      <div className={styles.main}>
        <SectionTabs
          label={t('Phần đem so')}
          value={section}
          onChange={setSection}
          sections={[
            { id: 'body', label: t('Body'), count: bodyCount },
            {
              id: 'headers',
              label: t('Headers'),
              count: headers.filter(({ ignored }) => !ignored).length,
            },
          ]}
          trailing={
            section === 'body' &&
            sides && (
              <>
                <IconButton
                  label={t('Tới chỗ khác trước đó')}
                  icon={ArrowUp}
                  size="sm"
                  disabled={!canStep}
                  onClick={() => view.current?.step(-1)}
                />
                <IconButton
                  label={t('Tới chỗ khác kế tiếp')}
                  icon={ArrowDown}
                  size="sm"
                  disabled={!canStep}
                  onClick={() => view.current?.step(1)}
                />
                <Segmented
                  label={t('Cách đặt hai bản')}
                  value={layout}
                  options={[
                    { value: 'columns', label: t('Hai cột'), icon: Columns2, hideLabel: true },
                    { value: 'lines', label: t('Một cột'), icon: Rows2, hideLabel: true },
                  ]}
                  onChange={setLayout}
                />
              </>
            )
          }
        />
        <div className={styles.content}>
          {section === 'body' ? (
            <BodyView answers={answers} sides={sides} layout={layout} ref={view} />
          ) : (
            <HeadersView titles={[left, right]} headers={headers} wanted={wanted} />
          )}
        </div>
      </div>
    </div>
  );
}

function Verdict({ answers: { count, form } }: { answers: ComparedAnswers }) {
  if (count) {
    return (
      <div role="status">
        <h3 className={styles.verdict}>{t('Khác nhau {count} chỗ', { count })}</h3>
      </div>
    );
  }
  const isWhole = form !== 'missing' && form !== 'cut';
  return (
    <div role="status">
      <h3 className={styles.verdict} data-same={isWhole || undefined}>
        {isWhole && <CircleCheck size={15} aria-hidden />}
        {isWhole ? t('Hai bên giống nhau') : t('Mã và header giống nhau')}
      </h3>
    </div>
  );
}
