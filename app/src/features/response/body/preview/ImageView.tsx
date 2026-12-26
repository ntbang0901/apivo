import { Maximize, ZoomIn, ZoomOut } from 'lucide-react';
import { useState } from 'react';
import { formatNumber, t } from '@/i18n';
import { Button, IconButton } from '@/ui/Button';
import { EmptyState } from '@/ui/Notice';
import styles from './Preview.module.css';

const SMALLEST = 0.1;
const LARGEST = 16;

/** Ảnh trên nền ca rô để thấy phần trong suốt. Mặc định vừa khung, không phóng to ảnh nhỏ. */
export function ImageView({ url }: { url: string }) {
  const [size, setSize] = useState<{ width: number; height: number } | null>(null);
  const [zoom, setZoom] = useState<number | null>(null);
  const [failed, setFailed] = useState(false);
  if (failed) {
    return (
      <EmptyState title={t('Không vẽ được ảnh này')}>
        {t('File có thể đã hỏng, hoặc là định dạng mà máy này không đọc được.')}
      </EmptyState>
    );
  }
  const change = (factor: number) =>
    setZoom((old) => Math.min(LARGEST, Math.max(SMALLEST, (old ?? 1) * factor)));
  return (
    <div className={styles.picture}>
      <div className={styles.bar}>
        <span className={styles.about}>
          {size &&
            t('{width} × {height} px', {
              width: formatNumber(size.width),
              height: formatNumber(size.height),
            })}
        </span>
        <IconButton label={t('Thu nhỏ')} icon={ZoomOut} size="sm" onClick={() => change(1 / 1.5)} />
        <Button
          size="sm"
          variant="ghost"
          title={t('Xem đúng cỡ ảnh')}
          onClick={() => setZoom(1)}
          className={styles.zoom}
        >
          {zoom === null ? t('Vừa khung') : `${formatNumber(zoom * 100)}%`}
        </Button>
        <IconButton label={t('Phóng to')} icon={ZoomIn} size="sm" onClick={() => change(1.5)} />
        <IconButton
          label={t('Vừa khung')}
          icon={Maximize}
          size="sm"
          active={zoom === null}
          onClick={() => setZoom(null)}
        />
      </div>
      <div className={styles.media}>
        <img
          src={url}
          alt={t('Ảnh mà server trả về')}
          className={zoom === null ? styles.fit : styles.image}
          style={zoom !== null && size ? { width: size.width * zoom, maxWidth: 'none' } : undefined}
          onLoad={({ currentTarget: { naturalWidth, naturalHeight } }) =>
            setSize({ width: naturalWidth, height: naturalHeight })
          }
          onError={() => setFailed(true)}
        />
      </div>
    </div>
  );
}
