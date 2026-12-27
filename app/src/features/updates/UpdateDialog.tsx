import { formatNumber, t } from '@/i18n';
import { platform } from '@/platform';
import { useSession } from '@/state/session';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { Markdown } from '@/ui/Markdown';
import { Banner } from '@/ui/Notice';
import { BusyLine } from '@/ui/Spinner';
import { checkForUpdate, installUpdate, reasonOf, restartToUpdate, useUpdates } from './state';
import styles from './UpdateDialog.module.css';

const RELEASES = 'https://github.com/ntbang0901/apivo/releases';

export function UpdateDialog({ onClose }: { onClose: () => void }) {
  const { stage, news, percent, problem } = useUpdates();
  const current = useSession(({ app }) => app?.version ?? '');
  if (!news) {
    const isChecking = stage === 'checking';
    return (
      <Dialog
        title={
          stage === 'current'
            ? t('{app} đang là bản mới nhất')
            : isChecking
              ? t('Đang tìm bản mới')
              : t('Chưa hỏi được bản mới')
        }
        description={t('Bản đang dùng: {version}', { version: current })}
        onClose={onClose}
        {...(problem && {
          onSubmit: () => void checkForUpdate(),
          submitLabel: t('Thử lại'),
        })}
      >
        {isChecking && <BusyLine>{t('Đang hỏi nơi phát hành…')}</BusyLine>}
        {problem && <Banner kind="error">{reasonOf(problem)}</Banner>}
      </Dialog>
    );
  }
  const isLoading = stage === 'loading';
  const isReady = stage === 'ready';
  return (
    <Dialog
      title={
        isReady
          ? t('{app} {version} đã sẵn sàng', { version: news.version })
          : t('Đã có {app} {version}', { version: news.version })
      }
      description={
        isReady
          ? t('Mở lại app để dùng bản mới. Chữ chưa lưu được giữ nguyên.')
          : t('Bản đang dùng: {version}', { version: current })
      }
      size="md"
      onClose={onClose}
      onSubmit={() => void (isReady ? restartToUpdate() : installUpdate())}
      submitLabel={isReady ? t('Mở lại ngay') : problem ? t('Thử lại') : t('Tải và cài')}
      submitDisabled={stage !== 'found' && !isReady}
      cancelLabel={isLoading ? t('Ẩn') : t('Để sau')}
      busy={isLoading}
      extra={
        <Button variant="ghost" onClick={() => void platform.openExternal(RELEASES)}>
          {t('Mọi bản phát hành')}
        </Button>
      }
    >
      {news.notes && <Markdown source={news.notes} className={styles.notes} />}
      {isLoading && (
        <div className={styles.loading}>
          <div
            role="progressbar"
            aria-label={t('Đang tải bản mới')}
            aria-valuenow={percent}
            aria-valuemin={0}
            aria-valuemax={100}
            className={styles.track}
          >
            <div className={styles.done} style={{ width: `${percent}%` }} />
          </div>
          <span className={styles.percent}>
            {percent < 100
              ? t('Đang tải, {percent}%', { percent: formatNumber(percent) })
              : t('Đang cài…')}
          </span>
        </div>
      )}
      {problem && <Banner kind="error">{reasonOf(problem)}</Banner>}
    </Dialog>
  );
}
