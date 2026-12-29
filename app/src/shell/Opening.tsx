import { useEffect, useState } from 'react';
import { t } from '@/i18n';
import { abandonOpening, useSession } from '@/state/session';
import { lastPart } from '@/state/workspaces';
import { Button } from '@/ui/Button';
import { BusyLine } from '@/ui/Spinner';
import styles from './Opening.module.css';

/** After this many ms the boot screen says what it is doing. */
export const NAMING = 2000;
/** After this many ms it says it is taking longer than usual and offers a way out. */
export const STUCK = 10_000;

/** How long it has waited: not worth mentioning, worth mentioning, or unusually long. */
export type Wait = 'brief' | 'long' | 'stuck';

/** `since` is measured by `performance.now()`. */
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

/** Shows that the just chosen workspace is being read, while other work can still be done meanwhile. */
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
