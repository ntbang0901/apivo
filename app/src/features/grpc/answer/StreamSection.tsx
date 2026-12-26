import { useSends } from '@/state/send';
import { MessageList } from '../../parts/messages/MessageList';
import { useCalls } from '../calls';
import styles from './Answer.module.css';

/** Tin gửi, tin nhận và các mốc của lời gọi, mới nhất ở trên. */
export function StreamSection({ id }: { id: string }) {
  const report = useSends((state) => state.reports[id]?.id);
  const log = useCalls((state) => state.running[id]?.log ?? (report && state.logs[report]));
  if (!log) return null;
  return (
    <div className={styles.stream}>
      <MessageList log={log} />
    </div>
  );
}
