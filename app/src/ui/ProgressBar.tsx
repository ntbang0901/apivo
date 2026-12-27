import { useBusy } from './delay';
import styles from './ProgressBar.module.css';

/** Đủ để mắt kịp thấy vạch chạy, kể cả khi server trả lời ngay. */
const SEEN = 500;

/**
 * Vạch chạy ở mép trên của vùng chứa nó (vùng đó cần `position: relative`). Hiện ngay khi bắt đầu để
 * người dùng biết cú bấm đã được nhận, nằm đè lên nên không đẩy gì xuống. Chỉ để nhìn: nơi dùng phải nói
 * bằng chữ cho trình đọc màn hình là đang làm gì.
 */
export function ProgressBar({ busy }: { busy: boolean }) {
  return useBusy(busy, SEEN, 0) && <div className={styles.bar} data-waiting="bar" aria-hidden />;
}
