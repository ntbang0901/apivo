import { useEffect, useRef } from 'react';
import { Banner } from '@/ui/Notice';
import styles from './server.module.css';

/** Why it failed. Its line is there from the start, so the buttons below stay where they are. */
export function Outcome({ failure }: { failure: string | null }) {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    // In a low window the end of the form is out of sight.
    if (failure) box.current?.scrollIntoView?.({ block: 'nearest' });
  }, [failure]);
  return (
    <div ref={box} className={styles.outcome}>
      {failure && <Banner kind="error">{failure}</Banner>}
    </div>
  );
}
