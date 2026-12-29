import { Maximize, ZoomIn, ZoomOut } from 'lucide-react';
import { useState } from 'react';
import { formatNumber, t } from '@/i18n';
import { useHeld, useHeldScroll } from '@/state/held';
import { Button, IconButton } from '@/ui/Button';
import styles from './Preview.module.css';
import { Unreadable } from './Unreadable';

const SMALLEST = 0.1;
const LARGEST = 16;

/** The image on a checkerboard to show transparency. Fits the pane by default, small images not enlarged. */
export function ImageView({ url }: { url: string }) {
  const [size, setSize] = useHeld<{ width: number; height: number } | null>(
    'image size',
    null,
    url,
  );
  const [zoom, setZoom] = useHeld<number | null>('image zoom', null);
  const [failed, setFailed] = useState(false);
  const scroll = useHeldScroll('image');
  if (failed) return <Unreadable title={t("This image can't be displayed")} />;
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
        <IconButton
          label={t('Zoom out')}
          icon={ZoomOut}
          size="sm"
          onClick={() => change(1 / 1.5)}
        />
        <Button
          size="sm"
          variant="ghost"
          title={t('Actual size')}
          onClick={() => setZoom(1)}
          className={styles.zoom}
        >
          {zoom === null ? t('Fit') : `${formatNumber(zoom * 100)}%`}
        </Button>
        <IconButton label={t('Zoom in')} icon={ZoomIn} size="sm" onClick={() => change(1.5)} />
        <IconButton
          label={t('Fit')}
          icon={Maximize}
          size="sm"
          active={zoom === null}
          onClick={() => setZoom(null)}
        />
      </div>
      <div ref={scroll} className={styles.media}>
        <img
          src={url}
          alt={t('Image returned by the server')}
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
