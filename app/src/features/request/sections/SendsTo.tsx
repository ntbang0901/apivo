import { Copy } from 'lucide-react';
import { t } from '@/i18n';
import { useDoc } from '@/state/docs';
import { usePreview } from '@/state/preview';
import { IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { showUrl } from '../../parts/url';
import styles from './sections.module.css';

/** Địa chỉ sẽ thật sự được gửi, khi nó khác chữ đang gõ: đã thay biến, đã điền đoạn đường dẫn. */
export function SendsTo({ id }: { id: string }) {
  const doc = useDoc<'request'>(id);
  const preview = usePreview(id);
  if (!doc || !preview?.url || preview.error || preview.url === showUrl(doc)) return null;
  const { url } = preview;
  return (
    <p className={styles.sendsTo}>
      <span>{t('Sẽ gửi tới')}</span>
      <code className="selectable" title={url}>
        {url}
      </code>
      <IconButton
        label={t('Chép địa chỉ thật')}
        icon={Copy}
        size="sm"
        // Giá trị bí mật đã che từ phần ruột, nên bản chép cũng che.
        onClick={() => void copyText(url, t('Đã sao chép'))}
      />
    </p>
  );
}
