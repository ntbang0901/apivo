import styles from './DropOverlay.module.css';
import { useFileDrag } from './drops';
import { Safe } from './Safe';

/** Covers the whole window while files are dragged in, so users know what dropping does. */
export function DropOverlay() {
  const taker = useFileDrag((state) => state.taker);
  if (!taker) return null;
  const Content = taker.overlay;
  return (
    <div className={styles.overlay}>
      <div className={styles.frame}>
        <Safe place={`drop:${taker.id}`} small>
          <Content />
        </Safe>
      </div>
    </div>
  );
}
