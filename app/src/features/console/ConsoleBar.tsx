import { ArrowDownToLine, Clock, Copy, Eye, Trash2 } from 'lucide-react';
import type { ConsoleEntry } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { formatDate, t } from '@/i18n';
import { platform } from '@/platform';
import { IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { SearchField } from '@/ui/TextField';
import { Segmented } from '@/ui/Toggle';
import { toast } from '@/ui/toast';
import styles from './ConsoleView.module.css';
import { TIME } from './EntryRow';
import { type Filter, textOf } from './entries';
import { showSecrets, useUnmasked } from './masking';
import { clearConsole } from './state';

interface Props {
  filter: Filter;
  onFilter: (filter: Filter) => void;
  query: string;
  onQuery: (query: string) => void;
  timed: boolean;
  onTimed: (timed: boolean) => void;
  /** The visible lines, before grouping. */
  shown: ConsoleEntry[];
  isEmpty: boolean;
}

export function ConsoleBar(props: Props) {
  const { filter, onFilter, query, onQuery, timed, onTimed, shown, isEmpty } = props;
  const unmasked = useUnmasked();
  return (
    <div className={styles.bar}>
      <Segmented
        label={t('Filter by type')}
        value={filter}
        options={[
          { value: 'all', label: t('All') },
          { value: 'error', label: t('Errors') },
          { value: 'warn', label: t('Warnings') },
          { value: 'log', label: t('Script output') },
          { value: 'network', label: t('Network') },
        ]}
        onChange={onFilter}
      />
      <SearchField
        label={t('Search the console')}
        value={query}
        onChange={onQuery}
        className={styles.search}
      />
      {/* Stay together when a narrow row has to wrap. */}
      <div className={styles.tools}>
        <IconButton
          label={t('Show times')}
          icon={Clock}
          size="sm"
          active={timed}
          onClick={() => onTimed(!timed)}
        />
        <IconButton
          label={t('Show secret values')}
          icon={Eye}
          size="sm"
          active={unmasked}
          onClick={() => void showSecrets(!unmasked)}
        />
        <IconButton
          label={t('Copy the visible lines')}
          icon={Copy}
          size="sm"
          disabled={!shown.length}
          onClick={() => void copyText(report(shown))}
        />
        <IconButton
          label={t('Save the visible lines to a file…')}
          icon={ArrowDownToLine}
          size="sm"
          disabled={!shown.length}
          onClick={() => void save(shown)}
        />
        <IconButton
          label={t('Clear console')}
          icon={Trash2}
          size="sm"
          disabled={isEmpty}
          onClick={() => void clearConsole()}
        />
      </div>
    </div>
  );
}

const report = (entries: ConsoleEntry[]) =>
  entries
    .map((entry) =>
      [formatDate(entry.at, TIME), entry.name, textOf(entry)].filter(Boolean).join('  '),
    )
    .join('\n');

async function save(entries: ConsoleEntry[]): Promise<void> {
  await attempt(t("Couldn't save the console"), async () => {
    const path = await platform.pickSavePath({ title: t('Save console'), name: 'console.txt' });
    if (!path) return;
    await call('console.save', { path, text: `${report(entries)}\n` });
    toast(t('Console saved'), { kind: 'ok', description: path });
  });
}
