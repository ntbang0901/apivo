import { ListFilter, X } from 'lucide-react';
import type { HistoryOutcome } from '@/engine/api';
import { t } from '@/i18n';
import { docOf } from '@/state/docs';
import { activeItem } from '@/state/tabs';
import { nameOf, nodeOf, pathTo } from '@/state/tree';
import { IconButton } from '@/ui/Button';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { EVERYTHING, feedOf } from './feeds';
import styles from './HistoryView.module.css';
import { changeFilter, type Filter, filterWords, outcomeName, useHistoryView } from './view';

const OUTCOMES: HistoryOutcome[] = ['success', 'clientError', 'serverError', 'noResponse'];
const METHODS = ['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'HEAD', 'OPTIONS'];

/** The collection holding what is open in the current tab. */
function openCollection() {
  const id = activeItem();
  const place = nodeOf(id) ? id : docOf(id ?? '')?.parent;
  const root = place ? pathTo(place)[0] : undefined;
  return root?.kind === 'collection' ? root : undefined;
}

function entriesFor(filter: Filter): MenuEntry[] {
  const { method, outcome, kept, within } = filter;
  const collection = nodeOf(within) ?? openCollection();
  // A custom method can be filtered on once it appears in the list.
  const used = feedOf(EVERYTHING)?.entries.map((entry) => entry.method) ?? [];
  const methods = [...new Set([...METHODS, ...(method ? [method] : []), ...used])];
  return [
    { heading: t('Result') },
    ...OUTCOMES.map((one) => ({
      label: outcomeName(one),
      checked: outcome === one,
      onSelect: () => changeFilter({ outcome: outcome === one ? null : one }),
    })),
    '-',
    {
      label: method ? t('Method: {method}', { method }) : t('Method'),
      items: methods.map((one) => ({
        label: one,
        checked: method === one,
        onSelect: () => changeFilter({ method: method === one ? null : one }),
      })),
    },
    '-',
    {
      label: t('Pinned only'),
      checked: kept,
      onSelect: () => changeFilter({ kept: !kept }),
    },
    {
      label: collection
        ? t('Only requests in “{name}”', { name: nameOf(collection) })
        : t('Only requests in the open collection'),
      checked: within !== null,
      disabled: !collection && !within,
      onSelect: () => changeFilter({ within: within ? null : (collection?.id ?? null) }),
    },
  ];
}

export function FilterMenu() {
  const filter = useHistoryView((state) => state.filter);
  return (
    <Menu align="end" items={() => entriesFor(filter)}>
      <IconButton
        label={t('Filter history')}
        icon={ListFilter}
        size="sm"
        active={filterWords(filter).length > 0}
      />
    </Menu>
  );
}

/** Says plainly what the list is filtered by, so it does not look like data loss. */
export function FilterLine() {
  const words = filterWords(useHistoryView((state) => state.filter));
  if (!words.length) return null;
  const clear = () => changeFilter({ method: null, outcome: null, kept: false, within: null });
  return (
    <div className={styles.filtering}>
      <span className={styles.words}>{words.join(' · ')}</span>
      <IconButton label={t('Clear filter')} icon={X} size="sm" onClick={clear} />
    </div>
  );
}
