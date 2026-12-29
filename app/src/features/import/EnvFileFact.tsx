import { FileClock } from 'lucide-react';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { openDifferences } from './EnvFileDiff';
import styles from './EnvFileFact.module.css';
import { fileNameOf, stopWatching, updateFromFile, useEnvFiles } from './envFiles';

/** Which file this environment takes values from, and whether that file just changed. */
export function EnvFileFact({ id }: { id: string }) {
  const watched = useEnvFiles(({ files }) => files.find(({ environment }) => environment === id));
  if (!watched) return null;
  const { path, state } = watched;
  const stop = (
    <Button size="sm" variant="ghost" onClick={() => void stopWatching(id)}>
      {t('Stop watching')}
    </Button>
  );
  if (state === 'same') {
    return (
      <div className={styles.fact}>
        <FileClock size={14} aria-hidden className={styles.icon} />
        <span className={styles.words}>
          {t('Watching')} <code title={path}>{path}</code>
        </span>
        {stop}
      </div>
    );
  }
  const file = fileNameOf(path);
  return (
    <Banner
      kind="warn"
      actions={
        <>
          {state === 'changed' && (
            <>
              <Button size="sm" onClick={() => openDifferences(id)}>
                {t('See differences')}
              </Button>
              <Button size="sm" onClick={() => void updateFromFile(id)}>
                {t('Update')}
              </Button>
            </>
          )}
          {stop}
        </>
      }
    >
      {state === 'changed'
        ? t('{file} has changed. This environment still has the old values.', { file })
        : t('Cannot find {path} any more. The variables keep their imported values.', { path })}
    </Banner>
  );
}
