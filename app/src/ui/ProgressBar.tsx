import { useBusy } from './delay';
import styles from './ProgressBar.module.css';

/**
 * Vạch chạy ở mép của vùng chứa nó, mặc định là mép dưới (vùng đó cần `position: relative`). Chỉ để
 * nhìn: nơi dùng phải nói bằng chữ cho trình đọc màn hình là đang làm gì.
 */
export function ProgressBar({ busy, at = 'bottom' }: { busy: boolean; at?: 'top' | 'bottom' }) {
  return useBusy(busy) && <div className={styles[at]} data-waiting="bar" aria-hidden />;
}
