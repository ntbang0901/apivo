import { presentableDiff } from '@codemirror/merge';
import { type ReactNode, useMemo } from 'react';
import type { SpotSide } from '@/engine/api';
import { t } from '@/i18n';
import { Badge } from '@/ui/Labels';
import styles from './questions.module.css';
import { detailName, spotText } from './words';

/** Longer than this it compares by line; per-character color in a narrow cell is unreadable. */
const SHORT = 400;

const isShort = (side: SpotSide | null) =>
  !side || (side.text.length <= SHORT && !side.text.includes('\n'));

export const areShort = (one: SpotSide | null, two: SpotSide | null) =>
  isShort(one) && isShort(two);

/** One version's text, with the parts differing from the other colored. */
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
  /** Long text is already in the two-version pane below. */
  isBrief: boolean;
}

export function SpotValue({ side, twin, isBrief }: Props) {
  if (!side) return <span className={styles.absent}>{t('Not in this version')}</span>;
  const text = spotText(side.text);
  return (
    <span className={styles.value}>
      {!isBrief &&
        (text ? (
          <Marked text={text} twin={twin && twin.text !== '' ? spotText(twin.text) : null} />
        ) : (
          <span className={styles.absent}>{t('(empty)')}</span>
        ))}
      {side.off && <Badge>{t('Off')}</Badge>}
      {side.more.map(({ key, text }) => (
        <span key={key} className={styles.detail}>
          {detailName(key)}: {text || t('(empty)')}
        </span>
      ))}
    </span>
  );
}
