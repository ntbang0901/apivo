import { presentableDiff } from '@codemirror/merge';
import { type ReactNode, useMemo } from 'react';
import type { SpotSide } from '@/engine/api';
import { t } from '@/i18n';
import { Badge } from '@/ui/Labels';
import styles from './questions.module.css';
import { detailName, spotText } from './words';

/** Dài hơn thế này thì so theo dòng, tô từng chữ trong ô hẹp không còn đọc được. */
const SHORT = 400;

const isShort = (side: SpotSide | null) =>
  !side || (side.text.length <= SHORT && !side.text.includes('\n'));

export const areShort = (one: SpotSide | null, two: SpotSide | null) =>
  isShort(one) && isShort(two);

/** Chữ của một bản, phần khác với bản kia được tô. */
function Marked({ text, twin }: { text: string; twin: string | null }) {
  const pieces = useMemo(() => {
    if (twin === null) return [text];
    const found: ReactNode[] = [];
    let at = 0;
    for (const { fromA, toA } of presentableDiff(text, twin)) {
      found.push(text.slice(at, fromA));
      if (toA > fromA) found.push(<mark key={fromA}>{text.slice(fromA, toA)}</mark>);
      at = toA;
    }
    return [...found, text.slice(at)];
  }, [text, twin]);
  return <span className={styles.text}>{pieces}</span>;
}

interface Props {
  side: SpotSide | null;
  twin: SpotSide | null;
  /** Chữ dài đã nằm trong khung so hai bản ở dưới. */
  isBrief: boolean;
}

export function SpotValue({ side, twin, isBrief }: Props) {
  if (!side) return <span className={styles.absent}>{t('Không có ở bản này')}</span>;
  const text = spotText(side.text);
  return (
    <span className={styles.value}>
      {!isBrief &&
        (text ? (
          <Marked text={text} twin={twin && twin.text !== '' ? spotText(twin.text) : null} />
        ) : (
          <span className={styles.absent}>{t('(để trống)')}</span>
        ))}
      {side.off && <Badge>{t('Đang tắt')}</Badge>}
      {side.more.map(({ key, text }) => (
        <span key={key} className={styles.detail}>
          {detailName(key)}: {text || t('(để trống)')}
        </span>
      ))}
    </span>
  );
}
