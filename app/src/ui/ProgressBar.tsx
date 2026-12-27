import { useBusy } from './delay';
import styles from './ProgressBar.module.css';

/**
 * Vạch chạy ở mép dưới của vùng chứa nó (vùng đó cần `position: relative`). Chỉ để nhìn: nơi dùng phải
 * nói bằng chữ cho trình đọc màn hình là đang làm gì.
 */
export function ProgressBar({ busy }: { busy: boolean }) {
  return useBusy(busy) && <div className={styles.bar} data-waiting="bar" aria-hidden />;
}
