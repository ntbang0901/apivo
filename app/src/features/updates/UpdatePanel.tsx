import clsx from 'clsx';
import { CircleAlert, CircleArrowUp, CircleCheck, type LucideIcon } from 'lucide-react';
import { useEffect } from 'react';
import { RELEASES_PAGE, shownVersion } from '@/brand/name';
import { formatNumber, t } from '@/i18n';
import { platform } from '@/platform';
import { useSession } from '@/state/session';
import { Button } from '@/ui/Button';
import { Markdown } from '@/ui/Markdown';
import { Spinner } from '@/ui/Spinner';
import { beSeen, checkForUpdate, reasonOf, restartToUpdate, type State, useUpdates } from './state';
import styles from './UpdatePanel.module.css';
import { update } from './update';

interface Face {
  /** Thiếu là đang làm dở, có vòng quay thế chỗ. */
  icon?: LucideIcon;
  tone?: 'ok' | 'error' | 'accent';
  title: string;
  hint: string;
  label: string;
  run?: () => void;
}

/**
 * Mọi bước của việc cập nhật diễn ra trong đúng khung này: chữ và nút đổi tại chỗ, không có gì mở ra
 * hay nhảy đi giữa chừng.
 */
export function UpdatePanel({ bare = false }: { bare?: boolean }) {
  const state = useUpdates();
  const { stage, news, percent } = state;
  const current = useSession(({ app }) => app?.version ?? '');
  useEffect(beSeen, []);

  const { icon: Icon, tone, title, hint, label, run } = faceOf(state, current);
  const isLoading = stage === 'loading';
  // Chưa biết gói nặng bao nhiêu, hoặc đã tải xong và đang cài: không có con số nào để chỉ.
  const isUncounted = percent === 0 || percent === 100;
  return (
    <div className={clsx(styles.panel, bare && styles.bare)}>
      <div className={styles.row}>
        <span className={clsx(styles.icon, tone && styles[tone])}>
          {Icon ? (
            <Icon key={title} size={20} strokeWidth={1.5} aria-hidden className={styles.fresh} />
          ) : (
            <Spinner size={18} instant />
          )}
        </span>
        <div className={styles.words}>
          <div role={tone === 'error' ? 'alert' : 'status'} className={styles.said}>
            <div key={title} className={clsx(styles.title, styles.fresh)}>
              {title}
            </div>
            {tone === 'error' && <div className={styles.hint}>{hint}</div>}
          </div>
          {/* Số phần trăm đổi liên tục, nên nằm ngoài vùng mà trình đọc màn hình đọc to. */}
          {tone !== 'error' && <div className={styles.hint}>{hint}</div>}
        </div>
        <Button
          variant={news && stage !== 'checking' ? 'primary' : 'default'}
          className={styles.act}
          data-first-focus
          disabled={!run}
          onClick={run}
        >
          {label}
        </Button>
        {isLoading && (
          <div
            role="progressbar"
            aria-label={t('Đang tải bản mới')}
            aria-valuemin={0}
            aria-valuemax={100}
            {...(isUncounted ? {} : { 'aria-valuenow': percent })}
            className={clsx(styles.track, isUncounted && styles.uncounted)}
          >
            <div className={styles.done} style={{ transform: `scaleX(${percent / 100})` }} />
          </div>
        )}
      </div>
      <div className={styles.fold} data-open={news?.notes ? '' : undefined}>
        <div>
          {news?.notes && (
            <div className={styles.notes}>
              <div className={styles.head}>
                <h4>{t('Có gì mới')}</h4>
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={() => void platform.openExternal(RELEASES_PAGE)}
                >
                  {t('Mọi bản phát hành')}
                </Button>
              </div>
              <Markdown source={news.notes} />
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

function faceOf({ stage, news, percent, problem }: State, now: string): Face {
  const using = t('Bản đang dùng: {version}', { version: shownVersion(now) });
  const check = () => void checkForUpdate();
  if (stage === 'checking')
    return { title: t('Đang tìm bản mới…'), hint: using, label: t('Tìm ngay') };
  if (problem) {
    const again = stage === 'ready' ? restartToUpdate : news ? update : checkForUpdate;
    return {
      icon: CircleAlert,
      tone: 'error',
      title: news ? t('Chưa cập nhật được') : t('Chưa hỏi được bản mới'),
      hint: reasonOf(problem),
      label: t('Thử lại'),
      run: () => void again(),
    };
  }
  const version = shownVersion(news?.version ?? now);
  switch (stage) {
    case 'found':
      return {
        icon: CircleArrowUp,
        tone: 'accent',
        title: t('Đã có {app} {version}', { version }),
        hint: using,
        label: t('Tải và cài'),
        run: () => void update(),
      };
    case 'loading':
      return {
        title:
          percent < 100
            ? t('Đang tải {app} {version}', { version })
            : t('Đang cài {app} {version}', { version }),
        hint:
          percent < 100
            ? t('{percent}%. Bạn cứ làm việc tiếp.', { percent: formatNumber(percent) })
            : t('Sắp xong.'),
        label: t('Tải và cài'),
      };
    case 'ready':
    case 'leaving':
      return {
        ...(stage === 'ready' && { icon: CircleCheck, run: () => void restartToUpdate() }),
        tone: 'ok',
        title:
          stage === 'ready' ? t('{app} {version} đã sẵn sàng', { version }) : t('Đang mở lại…'),
        hint: t('Mở lại app để dùng bản mới. Chữ chưa lưu được giữ nguyên.'),
        label: t('Mở lại ngay'),
      };
    case 'current':
      return {
        icon: CircleCheck,
        tone: 'ok',
        title: t('{app} đang là bản mới nhất'),
        hint: using,
        label: t('Tìm lại'),
        run: check,
      };
    default:
      return {
        icon: CircleArrowUp,
        title: t('Tìm bản mới'),
        hint: using,
        label: t('Tìm ngay'),
        run: check,
      };
  }
}
