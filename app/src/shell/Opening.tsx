import { useEffect, useState } from 'react';
import { t } from '@/i18n';
import { abandonOpening, useSession } from '@/state/session';
import { lastPart } from '@/state/workspaces';
import { Button } from '@/ui/Button';
import { BusyLine } from '@/ui/Spinner';
import styles from './Opening.module.css';

/** Sau chừng này ms thì màn khởi động nói đang làm gì. */
export const NAMING = 2000;
/** Sau chừng này ms thì nói là lâu hơn thường lệ và đưa lối ra. */
export const STUCK = 10_000;

/** Đã đợi bao lâu: chưa đáng nói, đáng nói, hay lâu khác thường. */
export type Wait = 'brief' | 'long' | 'stuck';

/** `since` tính theo `performance.now()`. */
export function useLingering(since: number): Wait {
  const [, redraw] = useState(0);
  const passed = performance.now() - since;
  const wait: Wait = passed >= STUCK ? 'stuck' : passed >= NAMING ? 'long' : 'brief';
  useEffect(() => {
    if (wait === 'stuck') return;
    const next = since + (wait === 'brief' ? NAMING : STUCK) - performance.now();
    const timer = setTimeout(() => redraw((count) => count + 1), next);
    return () => clearTimeout(timer);
  }, [since, wait]);
  return wait;
}

export const openingText = (path: string): string => t('Opening {name}…', { name: lastPart(path) });

/** Cho biết workspace vừa chọn đang được đọc, khi vẫn còn làm được việc khác trong lúc đợi. */
export function Opening() {
  const path = useSession((state) => state.opening);
  return path && <Line key={path} path={path} />;
}

function Line({ path }: { path: string }) {
  const [since] = useState(() => performance.now());
  const wait = useLingering(since);
  return (
    <BusyLine
      size={13}
      className={styles.opening}
      actions={
        wait === 'stuck' && (
          <Button size="sm" variant="ghost" onClick={abandonOpening}>
            {t('Stop opening')}
          </Button>
        )
      }
    >
      <span className={styles.name}>{openingText(path)}</span>
    </BusyLine>
  );
}
