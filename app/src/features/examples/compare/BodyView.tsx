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
  /** Hai bản chữ đặt cạnh nhau. `null` khi không có gì để đặt. */
  sides: { left: Side; right: Side } | null;
  layout: CompareLayout;
  ref: Ref<CompareHandle | null>;
}

/** Body của hai bên, hoặc lý do không đặt chúng cạnh nhau được. */
export function BodyView({ answers, sides, layout, ref }: Props) {
  const { form, bodyCount, sizes, problem, texts } = answers;
  const [left, right] = sizes.map(formatBytes);
  if (form === 'missing') {
    return (
      <EmptyState title={t('Một bên không còn giữ body')}>
        {t('Body quá lớn hoặc cài đặt lịch sử không giữ body, nên chỉ so được mã và header.')}
      </EmptyState>
    );
  }
  if (form === 'cut') {
    return (
      <EmptyState title={t('Ví dụ chỉ giữ phần đầu của body')}>
        {t('Vì vậy chỉ so được mã trạng thái và header.')}
      </EmptyState>
    );
  }
  if (form === 'bytes') {
    return (
      <EmptyState
        title={bodyCount ? t('Hai body nhị phân khác nhau') : t('Hai body nhị phân giống hệt nhau')}
      >
        {t('Bên trái {left}, bên phải {right}.', { left: left ?? '', right: right ?? '' })}
      </EmptyState>
    );
  }
  return (
    <>
      {problem && <Banner kind="warn">{t('So theo từng dòng, vì {problem}.', { problem })}</Banner>}
      {texts?.rearranged && (
        <Banner>
          {t(
            'Bên phải đã được xếp lại theo thứ tự của bên trái, để chỗ giống nhau nằm ngang nhau.',
          )}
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
        <EmptyState title={t('Body quá dài để đặt cạnh nhau')}>
          <span className={styles.note}>
            {t('Danh sách chỗ khác nhau vẫn được tính trên cả body.')}
          </span>
        </EmptyState>
      )}
    </>
  );
}
