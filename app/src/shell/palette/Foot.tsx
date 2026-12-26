import { t } from '@/i18n';
import { Kbd } from '@/ui/Kbd';
import type { Entry } from './entries';
import styles from './Foot.module.css';
import { PREFIXES, type Prefix } from './find';

interface FootProps {
  entry: Entry | undefined;
  prefix: Prefix | null;
  onPrefix: (prefix: Prefix) => void;
}

/** Nhắc phím dùng được với dòng đang chọn, và các ký tự thu hẹp việc tìm. */
export function Foot({ entry, prefix, onPrefix }: FootProps) {
  const names: Record<Prefix, string> = {
    '>': t('lệnh'),
    '@': t('đổi môi trường'),
    '#': t('nhãn'),
    '/': t('đường dẫn API'),
  };
  return (
    <div className={styles.foot}>
      {entry?.run && (
        <span>
          <Kbd keys="Enter" /> {entry.action}
        </span>
      )}
      {entry?.kind === 'request' && (
        <span>
          <Kbd keys="Mod+Enter" /> {t('Mở và gửi')}
        </span>
      )}
      {entry?.item && (
        <span>
          <Kbd keys="Alt+Enter" /> {t('Mở cạnh bên')}
        </span>
      )}
      <span className={styles.prefixes}>
        {PREFIXES.map((one) => (
          <button
            key={one}
            type="button"
            aria-pressed={one === prefix}
            onClick={() => onPrefix(one)}
          >
            <kbd>{one}</kbd> {names[one]}
          </button>
        ))}
      </span>
    </div>
  );
}
