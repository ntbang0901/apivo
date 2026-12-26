import styles from './DropOverlay.module.css';
import { useFileDrag } from './drops';

/** Phủ lên cả cửa sổ khi đang kéo file từ ngoài vào, để người dùng biết thả thì chuyện gì xảy ra. */
export function DropOverlay() {
  const taker = useFileDrag((state) => state.taker);
  if (!taker) return null;
  const Content = taker.overlay;
  return (
    <div className={styles.overlay}>
      <div className={styles.frame}>
        <Content />
      </div>
    </div>
  );
}
