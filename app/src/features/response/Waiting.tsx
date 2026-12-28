import { useEffect, useState } from 'react';
import { t } from '@/i18n';
import { useSends } from '@/state/send';
import { Button } from '@/ui/Button';
import { elapsed } from '../request/elapsed';
import { cancel } from '../request/UrlBar';
import styles from './NoResponse.module.css';

/** Nối tới một máy đang chạy thì dù ở xa cũng xong trong chừng này. */
const USUAL = 5000;

/** Khung response trong lúc chưa có gì về: nói đúng đang đợi điều gì, đã bao lâu, và cách ngừng. */
export function Waiting({ id }: { id: string }) {
  const sending = useSends((state) => state.sending[id]);
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 100);
    return () => clearInterval(timer);
  }, []);
  const connecting = sending?.connecting;
  const store = sending?.stores?.[0];
  return (
    <div className={styles.middle}>
      <div role="status" className={styles.what}>
        {store ? (
          <p>{t('Đang lấy giá trị từ kho “{store}”…', { store })}</p>
        ) : connecting ? (
          <Connecting key={connecting} to={connecting} />
        ) : (
          <p>
            {connecting === null ? t('Đã gửi, đang chờ server trả lời…') : t('Đang chuẩn bị gửi…')}
          </p>
        )}
      </div>
      <p className={styles.clock}>{elapsed(now - (sending?.startedAt ?? now))}</p>
      <Button size="sm" onClick={() => void cancel(id)}>
        {t('Ngừng gửi')}
      </Button>
    </div>
  );
}

function Connecting({ to }: { to: string }) {
  const [isLong, setLong] = useState(false);
  useEffect(() => {
    const timer = setTimeout(() => setLong(true), USUAL);
    return () => clearTimeout(timer);
  }, []);
  return (
    <>
      <p>{t('Đang kết nối tới {to}…', { to })}</p>
      {isLong && (
        <p>
          {t(
            'Máy này chưa trả lời. Có thể nó đang tắt, hoặc mạng bạn đang dùng không tới được nó: hãy kiểm tra VPN và tường lửa.',
          )}
        </p>
      )}
    </>
  );
}
