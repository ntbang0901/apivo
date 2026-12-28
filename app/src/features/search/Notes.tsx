import { formatNumber, t } from '@/i18n';
import { Banner, EmptyState } from '@/ui/Notice';
import { BusyLine } from '@/ui/Spinner';
import { listed } from '../parts/titles';
import styles from './SearchView.module.css';
import { useSearch } from './state';

const MOST_NAMED = 3;

/** Những phần mà danh sách kết quả chưa nói tới. */
export function Notes() {
  const result = useSearch((state) => state.result);
  if (!result) return null;
  const shown = result.items.reduce((sum, { hits }) => sum + hits.length, 0);
  const hidden = result.total - shown;
  const { skipped, unread } = result;
  return (
    <>
      {hidden > 0 && (
        <Banner>
          {t(
            'Showing the first {shown} matches, {hidden} more are hidden. Type more or add a filter to see them all.',
            {
              shown: formatNumber(shown),
              hidden: formatNumber(hidden),
            },
          )}
        </Banner>
      )}
      {skipped.length > 0 && (
        <Banner kind="warn">
          {t(
            'This expression takes too many steps, so parts of {names} were not searched. Try a simpler expression.',
            { names: listed(skipped, MOST_NAMED) },
          )}
        </Banner>
      )}
      {unread.length > 0 && (
        <Banner kind="warn">
          {t(
            'The files of {names} are broken, so they were not searched. Open them from the tree to see why.',
            {
              names: listed(unread, MOST_NAMED),
            },
          )}
        </Banner>
      )}
    </>
  );
}

export function Nothing() {
  const { wanted, result, busy, problem } = useSearch();
  if (busy) {
    return (
      <BusyLine size={16} className={styles.waiting}>
        {t('Searching…')}
      </BusyLine>
    );
  }
  if (problem) return null;
  if (!wanted.text) {
    return (
      <p className={styles.hint}>
        {t(
          'Searches names, addresses, headers, bodies, scripts, docs, variables and examples. Secret variables are never searched, and text in secret fields is never shown.',
        )}
      </p>
    );
  }
  if (!result) return null;
  const isFiltered = Boolean(
    wanted.places.length || wanted.methods.length || wanted.tags.length || wanted.within,
  );
  return (
    <EmptyState title={t('Nothing matches')}>
      {isFiltered && t('Filters are on. Clear them to search the whole workspace.')}
    </EmptyState>
  );
}
