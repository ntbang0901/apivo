import { Copy } from 'lucide-react';
import { t } from '@/i18n';
import { useDoc } from '@/state/docs';
import { usePreview } from '@/state/preview';
import { IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { showUrl } from '../../parts/url';
import styles from './sections.module.css';

/**
 * The address that will really be sent, when it differs from what is typed: variables replaced, path segments
 * filled.
 */
export function SendsTo({ id }: { id: string }) {
  const doc = useDoc<'request'>(id);
  const preview = usePreview(id);
  if (!doc || !preview?.url || preview.error || preview.url === showUrl(doc)) return null;
  const { url } = preview;
  return (
    <p className={styles.sendsTo}>
      <span>{t('Sends to')}</span>
      <code className="selectable" title={url}>
        {url}
      </code>
      <IconButton
        label={t('Copy this URL')}
        icon={Copy}
        size="sm"
        // Secret values come masked from the engine, so copies are masked too.
        onClick={() => void copyText(url, t('Copied'))}
      />
    </p>
  );
}
