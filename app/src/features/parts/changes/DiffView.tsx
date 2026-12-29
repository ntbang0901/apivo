import { Columns2, Rows2 } from 'lucide-react';
import { type ReactNode, useRef } from 'react';
import { type CompareHandle, CompareView, type Side } from '@/editor/CompareView';
import type { CodeLanguage } from '@/editor/languages';
import type { PartChange } from '@/engine/api';
import { t } from '@/i18n';
import { useMemory } from '@/state/memory';
import { IconButton } from '@/ui/Button';
import styles from './changes.module.css';
import { describePart } from './describe';

interface Props {
  parts: PartChange[];
  before: Side;
  after: Side;
  language?: CodeLanguage;
  /** A button on each part, for example restoring just that part. */
  partAction?: (part: string) => ReactNode;
}

/** The first line of part `part` in YAML, counted from 1. */
function lineOf(text: string, part: string): number | null {
  const at = text.split('\n').findIndex((line) => line.startsWith(`${part}:`));
  return at < 0 ? null : at + 1;
}

/** What changed per part of the item, then the two YAML versions side by side. */
export function DiffView({ parts, before, after, language = 'yaml', partAction }: Props) {
  const [layout, setLayout] = useMemory<'columns' | 'lines'>('diff layout', 'columns', 'app');
  const compare = useRef<CompareHandle>(null);
  return (
    <div className={styles.diff}>
      <div className={styles.head}>
        <ul className={styles.parts} aria-label={t('Changed parts')}>
          {parts.map((part) => (
            <li key={`${part.part} ${part.name} ${part.kind}`}>
              <button
                type="button"
                className={styles.part}
                onClick={() =>
                  compare.current?.goTo(
                    lineOf(before.text, part.part),
                    lineOf(after.text, part.part),
                  )
                }
              >
                {describePart(part)}
              </button>
              {partAction?.(part.part)}
            </li>
          ))}
          {!parts.length && before.text && after.text && before.text !== after.text && (
            <li className={styles.quiet}>{t('Only the way the file is written differs')}</li>
          )}
        </ul>
        <fieldset className={styles.layout}>
          <legend className="sr-only">{t('Compare layout')}</legend>
          <IconButton
            label={t('Side by side')}
            icon={Columns2}
            size="sm"
            active={layout === 'columns'}
            onClick={() => setLayout('columns')}
          />
          <IconButton
            label={t('Inline')}
            icon={Rows2}
            size="sm"
            active={layout === 'lines'}
            onClick={() => setLayout('lines')}
          />
        </fieldset>
      </div>
      <div className={styles.compare}>
        <CompareView
          ref={compare}
          left={before}
          right={after}
          layout={layout}
          language={language}
          bare
        />
      </div>
    </div>
  );
}
