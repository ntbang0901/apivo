import { FileClock } from 'lucide-react';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { openDifferences } from './EnvFileDiff';
import styles from './EnvFileFact.module.css';
import { fileNameOf, stopWatching, updateFromFile, useEnvFiles } from './envFiles';

/** Môi trường này lấy giá trị từ file nào, và file đó có vừa đổi không. */
export function EnvFileFact({ id }: { id: string }) {
  const watched = useEnvFiles(({ files }) => files.find(({ environment }) => environment === id));
  if (!watched) return null;
  const { path, state } = watched;
  const stop = (
    <Button size="sm" variant="ghost" onClick={() => void stopWatching(id)}>
      {t('Thôi theo dõi')}
    </Button>
  );
  if (state === 'same') {
    return (
      <div className={styles.fact}>
        <FileClock size={14} aria-hidden className={styles.icon} />
        <span className={styles.words}>
          {t('Đang theo dõi file')} <code title={path}>{path}</code>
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
                {t('Xem khác gì')}
              </Button>
              <Button size="sm" onClick={() => void updateFromFile(id)}>
                {t('Cập nhật')}
              </Button>
            </>
          )}
          {stop}
        </>
      }
    >
      {state === 'changed'
        ? t('File {file} đã đổi, môi trường này vẫn đang giữ giá trị cũ.', { file })
        : t('Không còn thấy file {path}. Các biến vẫn giữ giá trị đã nhập.', { path })}
    </Banner>
  );
}
