import { call } from '@/engine/client';
import { useRefreshed } from '@/features/parts/useLoaded';
import { formatDate, sentence, t } from '@/i18n';
import { useDoc } from '@/state/docs';
import { Button } from '@/ui/Button';
import { confirm } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { toastError } from '@/ui/toast';
import { openCompare, openLink, recordOf } from './actions';
import styles from './specification.module.css';
import { useVersion } from './version';

async function unlink(collection: string): Promise<void> {
  const agreed = await confirm({
    title: t('Unlink from the specification?'),
    message: t('The requests stay as they are. What the specification last gave is forgotten.'),
    confirmLabel: t('Unlink'),
  });
  if (!agreed) return;
  try {
    await call('spec.unlink', { collection });
  } catch (error) {
    toastError(t("Couldn't unlink"), error);
  }
}

/** The state of a linked collection, read again when the workspace changes or the window returns. */
export function useSpecState(collection: string) {
  const record = recordOf(useDoc<'collection'>(collection));
  const version = useVersion((state) => state.version);
  const key = record?.source
    ? JSON.stringify([collection, record.source, record.hash, record.applied, version])
    : null;
  return { record, ...useRefreshed(key, () => call('spec.state', { collection })) };
}

const isAddress = (source: string) => /^https?:/i.test(source);

export function SpecSection({ id }: { id: string }) {
  const { record, value, problem } = useSpecState(id);
  if (!record?.source) return null;
  const { source, applied } = record;
  const trouble = value?.problem ?? problem;
  return (
    <div className={styles.section}>
      {trouble && <Banner kind="warn">{sentence(trouble)}</Banner>}
      <dl className={styles.facts}>
        <dt>{t('Source')}</dt>
        <dd className="mono">{source}</dd>
        {applied && (
          <>
            <dt>{t('Last applied')}</dt>
            <dd>{formatDate(applied, { dateStyle: 'medium', timeStyle: 'short' })}</dd>
          </>
        )}
      </dl>
      {isAddress(source) && (
        <p className={styles.reason}>{t('The address is read only when you compare.')}</p>
      )}
      <div className={styles.buttons}>
        <Button variant="primary" onClick={() => void openCompare(id)}>
          {t('Compare…')}
        </Button>
        <Button onClick={() => void openLink(id, source)}>{t('Change source…')}</Button>
        <Button onClick={() => void unlink(id)}>{t('Unlink')}</Button>
      </div>
    </div>
  );
}
