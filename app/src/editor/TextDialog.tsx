import { formatDate, t } from '@/i18n';
import { Button } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Dialog } from '@/ui/Dialog';
import styles from './TextDialog.module.css';
import type { Jwt } from './transform';

interface Props {
  title: string;
  text: string;
  onClose: () => void;
}

/** Kết quả đổi một đoạn chữ ở nơi không sửa được, để chép đi. */
export function TextDialog({ title, text, onClose }: Props) {
  return (
    <Dialog
      title={title}
      onClose={onClose}
      extra={
        <Button data-first-focus onClick={() => void copyText(text)}>
          {t('Sao chép')}
        </Button>
      }
    >
      <pre className={styles.text}>{text}</pre>
    </Dialog>
  );
}

/** Xa hơn thế này thì JavaScript không viết ra được ngày. */
const FURTHEST = 8.64e15;
const WHEN: Intl.DateTimeFormatOptions = { dateStyle: 'medium', timeStyle: 'medium' };
const TIMES: Record<string, () => string> = {
  iat: () => t('Cấp lúc'),
  nbf: () => t('Dùng được từ'),
  exp: () => t('Hết hạn'),
};

export function JwtDialog({
  jwt: { header, payload },
  onClose,
}: {
  jwt: Jwt;
  onClose: () => void;
}) {
  const { exp } = payload;
  const isExpired = typeof exp === 'number' && exp * 1000 < Date.now();
  return (
    <Dialog
      title={t('Nội dung JWT')}
      size="md"
      onClose={onClose}
      description={t('App chỉ đọc nội dung, chưa kiểm chữ ký.')}
      extra={
        <Button data-first-focus onClick={() => void copyText(JSON.stringify(payload, null, 2))}>
          {t('Sao chép nội dung')}
        </Button>
      }
    >
      <div className={styles.jwt}>
        {Object.entries(TIMES).map(([key, name]) => {
          const at = payload[key];
          return (
            typeof at === 'number' &&
            Math.abs(at * 1000) <= FURTHEST && (
              <div key={key} className={styles.time}>
                <span>{name()}</span>
                <span className="selectable">{formatDate(at * 1000, WHEN)}</span>
                {key === 'exp' && isExpired && (
                  <strong className={styles.expired}>{t('Đã hết hạn')}</strong>
                )}
              </div>
            )
          );
        })}
        <h3>{t('Phần đầu')}</h3>
        <pre className={styles.text}>{JSON.stringify(header, null, 2)}</pre>
        <h3>{t('Nội dung')}</h3>
        <pre className={styles.text}>{JSON.stringify(payload, null, 2)}</pre>
      </div>
    </Dialog>
  );
}
