import { FileQuestion } from 'lucide-react';
import type { ContentKind } from '@/engine/api';
import { t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { EmptyState } from '@/ui/Notice';
import styles from './BodySection.module.css';

interface Props {
  kind: ContentKind;
  mime: string;
  url: string;
  size: number;
}

export function Media({ kind, mime, url, size }: Props) {
  if (kind === 'pdf') return <iframe title="PDF" src={url} className={styles.page} />;
  if (kind === 'binary') {
    return (
      <EmptyState icon={FileQuestion} title={t('Nội dung này không phải là chữ')}>
        {t('{mime}, {size}. Hãy lưu thành file để mở bằng chương trình khác.', {
          mime: mime || t('Không rõ loại nội dung'),
          size: formatBytes(size),
        })}
      </EmptyState>
    );
  }
  return (
    <div className={styles.media}>
      {kind === 'image' && (
        <img src={url} alt={t('Ảnh mà server trả về')} className={styles.image} />
      )}
      {/* biome-ignore lint/a11y/useMediaCaption: nội dung từ server, không có phụ đề đi kèm */}
      {kind === 'audio' && <audio src={url} controls />}
      {/* biome-ignore lint/a11y/useMediaCaption: nội dung từ server, không có phụ đề đi kèm */}
      {kind === 'video' && <video src={url} controls className={styles.image} />}
    </div>
  );
}
