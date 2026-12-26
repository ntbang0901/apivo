import { formatNumber, t } from '@/i18n';
import { useSends } from '@/state/send';
import { MessageList } from '../../parts/messages/MessageList';
import { useCalls } from '../calls';
import styles from './Answer.module.css';

/** Gộp metadata của một mốc vào một thẻ, để câu trạng thái đứng sau nó không bị đẩy mất. */
const metadataCount = (tags: [string, string][]) =>
  tags.length > 0 && (
    <span
      className={styles.count}
      title={tags.map(([name, value]) => `${name}: ${value}`).join('\n')}
    >
      {t('{count} metadata', { count: formatNumber(tags.length) })}
    </span>
  );

/** Tin gửi, tin nhận và các mốc của lời gọi, mới nhất ở trên. */
export function StreamSection({ id }: { id: string }) {
  const report = useSends((state) => state.reports[id]?.id);
  const log = useCalls((state) => state.running[id]?.log ?? (report && state.logs[report]));
  if (!log) return null;
  return (
    <div className={styles.stream}>
      <MessageList log={log} tags={metadataCount} />
    </div>
  );
}
