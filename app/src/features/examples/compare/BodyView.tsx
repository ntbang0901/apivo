import type { Ref } from 'react';
import {
  type CompareHandle,
  type CompareLayout,
  CompareView,
  type Side,
} from '@/editor/CompareView';
import type { ComparedAnswers } from '@/engine/api';
import { t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { Banner, EmptyState } from '@/ui/Notice';
import styles from './compare.module.css';

interface Props {
  answers: ComparedAnswers;
  /** Two texts side by side. `null` when there is nothing to show. */
  sides: { left: Side; right: Side } | null;
  layout: CompareLayout;
  ref: Ref<CompareHandle | null>;
}

/** The bodies of both sides, or why they cannot be shown side by side. */
export function BodyView({ answers, sides, layout, ref }: Props) {
  const { form, bodyCount, sizes, problem, texts } = answers;
  const [left, right] = sizes.map(formatBytes);
  if (form === 'missing') {
    return (
      <EmptyState title={t('One side no longer has its body')}>
        {t(
          'The body was too large or history is set not to keep bodies, so only the status and headers were compared.',
        )}
      </EmptyState>
    );
  }
  if (form === 'cut') {
    return (
      <EmptyState title={t('The example only keeps the start of the body')}>
        {t('So only the status and headers were compared.')}
      </EmptyState>
    );
  }
  if (form === 'bytes') {
    return (
      <EmptyState
        title={bodyCount ? t('The binary bodies differ') : t('The binary bodies are identical')}
      >
        {t('Left {left}, right {right}.', { left: left ?? '', right: right ?? '' })}
      </EmptyState>
    );
  }
  return (
    <>
      {problem && (
        <Banner kind="warn">{t('Compared line by line because {problem}.', { problem })}</Banner>
      )}
      {texts?.rearranged && (
        <Banner>
          {t('The right side was rearranged to follow the left, so matching parts line up.')}
        </Banner>
      )}
      {sides ? (
        <CompareView
          bare
          ref={ref}
          left={sides.left}
          right={sides.right}
          layout={layout}
          language={form === 'json' ? 'json' : 'text'}
        />
      ) : (
        <EmptyState title={t('The body is too long to show side by side')}>
          <span className={styles.note}>
            {t('The list of differences still covers the whole body.')}
          </span>
        </EmptyState>
      )}
    </>
  );
}
