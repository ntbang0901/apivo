import { useEffect, useState } from 'react';
import { t } from '@/i18n';
import { useSends } from '@/state/send';
import { EmptyState } from '@/ui/Notice';

/** Nối tới một máy đang chạy thì dù ở xa cũng xong trong chừng này. */
const USUAL = 5000;

/** Khung response trong lúc chưa có gì về: nói đúng đang đợi điều gì. */
export function Waiting({ id }: { id: string }) {
  const connecting = useSends((state) => state.sending[id]?.connecting);
  if (connecting) return <Connecting key={connecting} to={connecting} />;
  return (
    <EmptyState
      title={connecting === null ? t('Đã gửi, đang chờ server trả lời…') : t('Đang chuẩn bị gửi…')}
    />
  );
}

function Connecting({ to }: { to: string }) {
  const [isLong, setLong] = useState(false);
  useEffect(() => {
    const timer = setTimeout(() => setLong(true), USUAL);
    return () => clearTimeout(timer);
  }, []);
  return (
    <EmptyState title={t('Đang kết nối tới {to}…', { to })}>
      {isLong &&
        t(
          'Máy này chưa trả lời. Có thể nó đang tắt, hoặc mạng bạn đang dùng không tới được nó: hãy kiểm tra VPN và tường lửa.',
        )}
    </EmptyState>
  );
}
