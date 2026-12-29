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
  /** Missing means in progress, with a spinner in its place. */
  icon?: LucideIcon;
  tone?: 'ok' | 'error' | 'accent';
  title: string;
  hint: string;
  label: string;
  run?: () => void;
}

/**
 * Every update step happens in this very panel: text and button change in place, nothing opens or jumps
 * midway.
 */
export function UpdatePanel({ bare = false }: { bare?: boolean }) {
  const state = useUpdates();
  const { stage, news, percent } = state;
  const current = useSession(({ app }) => app?.version ?? '');
  useEffect(beSeen, []);

  const { icon: Icon, tone, title, hint, label, run } = faceOf(state, current);
  const isLoading = stage === 'loading';
  // The package size is unknown, or it is downloaded and installing: there is no number to show.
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
          {/* The percentage changes constantly, so it sits outside the region screen readers announce. */}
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
            aria-label={t('Downloading the update')}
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
                <h4>{t('What’s new')}</h4>
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={() => void platform.openExternal(RELEASES_PAGE)}
                >
                  {t('All releases')}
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
  const using = t('Current version: {version}', { version: shownVersion(now) });
  const check = () => void checkForUpdate();
  if (stage === 'checking')
    return { title: t('Checking for updates…'), hint: using, label: t('Check now') };
  if (problem) {
    const again = stage === 'ready' ? restartToUpdate : news ? update : checkForUpdate;
    return {
      icon: CircleAlert,
      tone: 'error',
      title: news ? t('Could not update') : t('Could not check for updates'),
      hint: reasonOf(problem),
      label: t('Try again'),
      run: () => void again(),
    };
  }
  const version = shownVersion(news?.version ?? now);
  switch (stage) {
    case 'found':
      return {
        icon: CircleArrowUp,
        tone: 'accent',
        title: t('{app} {version} is available', { version }),
        hint: using,
        label: t('Download and install'),
        run: () => void update(),
      };
    case 'loading':
      return {
        title:
          percent < 100
            ? t('Downloading {app} {version}', { version })
            : t('Installing {app} {version}', { version }),
        hint:
          percent < 100
            ? t('{percent}%. You can keep working.', { percent: formatNumber(percent) })
            : t('Almost done.'),
        label: t('Download and install'),
      };
    case 'ready':
    case 'leaving':
      return {
        ...(stage === 'ready' && { icon: CircleCheck, run: () => void restartToUpdate() }),
        tone: 'ok',
        title: stage === 'ready' ? t('{app} {version} is ready', { version }) : t('Restarting…'),
        hint: t('Restart to finish updating. Unsaved changes are kept.'),
        label: t('Restart now'),
      };
    case 'current':
      return {
        icon: CircleCheck,
        tone: 'ok',
        title: t('{app} is up to date'),
        hint: using,
        label: t('Check again'),
        run: check,
      };
    default:
      return {
        icon: CircleArrowUp,
        title: t('Check for a new version'),
        hint: using,
        label: t('Check now'),
        run: check,
      };
  }
}
