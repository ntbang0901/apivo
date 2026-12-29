import { Columns3, Layers, Plus } from 'lucide-react';
import { useState } from 'react';
import { formatNumber, t } from '@/i18n';
import { score } from '@/search/match';
import { ItemIcon } from '@/shell/ItemIcon';
import { useEnvironments } from '@/state/environments';
import { useAllLocalValues } from '@/state/localValues';
import { useMemory } from '@/state/memory';
import { openItem } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { ask } from '@/ui/dialogs';
import { Menu } from '@/ui/Menu';
import { EmptyState } from '@/ui/Notice';
import { SearchField } from '@/ui/TextField';
import { Checkbox } from '@/ui/Toggle';
import { nameProblem } from '../../parts/variableName';
import { addEnvironment } from '../actions';
import { CompareCell } from './CompareCell';
import styles from './CompareTab.module.css';
import { compareRows } from './rows';

const NONE: string[] = [];

/** All environments side by side, to see at once which variables exist in one and not another. */
export function CompareTab() {
  const { environments, nodes } = useTree();
  const [hidden, setHidden] = useMemory('compareHidden', NONE);
  const [query, setQuery] = useState('');
  const [onlyMissing, setOnlyMissing] = useState(false);
  const [added, setAdded] = useState<string[]>([]);
  // A hidden column can still be where a shown column takes variables from.
  const docs = useEnvironments(environments);
  const columns = environments.filter((id) => !hidden.includes(id));
  const localOf = useAllLocalValues(environments);
  const rows = compareRows(columns, docs, localOf, added);
  const missing = rows.filter(({ isMissing }) => isMissing).length;
  const shown = rows.filter(
    (row) => (!onlyMissing || row.isMissing) && (!query || score(query, row.name) > 0),
  );

  if (!environments.length) {
    return (
      <EmptyState
        icon={Layers}
        title={t('No environments yet')}
        actions={
          <Button icon={Plus} onClick={() => void addEnvironment()}>
            {t('Create environment')}
          </Button>
        }
      >
        {t(
          'Each environment holds one set of values, such as the server address for testing or for production.',
        )}
      </EmptyState>
    );
  }
  const add = async () => {
    const name = await ask({
      title: t('Add variable'),
      label: t('Variable name'),
      initial: '',
      submitLabel: t('Add'),
      check: nameProblem,
    });
    if (!name) return;
    setQuery('');
    setOnlyMissing(false);
    setAdded((names) => [...names, name]);
  };
  return (
    <div className={styles.compare}>
      <header className={styles.bar}>
        <SearchField
          label={t('Find a variable')}
          value={query}
          onChange={setQuery}
          className={styles.search}
        />
        <Checkbox
          label={
            missing
              ? t('Missing only ({count})', { count: formatNumber(missing) })
              : t('Missing only')
          }
          checked={onlyMissing}
          onChange={setOnlyMissing}
        />
        <span className={styles.last} />
        <Menu
          align="end"
          items={environments.map((id) => ({
            label: nodes[id]?.name ?? id,
            icon: Layers,
            color: nodes[id]?.color ?? undefined,
            checked: !hidden.includes(id),
            stay: true,
            onSelect: () =>
              setHidden((ids) =>
                ids.includes(id) ? ids.filter((one) => one !== id) : [...ids, id],
              ),
          }))}
        >
          <Button size="sm" icon={Columns3}>
            {t('Columns')}
          </Button>
        </Menu>
        <Button size="sm" icon={Plus} onClick={() => void add()}>
          {t('Add variable')}
        </Button>
      </header>
      <div className={styles.scroll}>
        <table className={styles.table} aria-label={t('Compare environments')}>
          <thead>
            <tr>
              <th scope="col">{t('Name')}</th>
              {columns.map((id) => {
                const node = nodes[id];
                return (
                  <th key={id} scope="col">
                    <button type="button" className={styles.open} onClick={() => openItem(id)}>
                      {node && <ItemIcon node={node} />}
                      <span title={node?.name}>{node?.name ?? id}</span>
                    </button>
                  </th>
                );
              })}
            </tr>
          </thead>
          <tbody>
            {shown.map((row) => (
              <tr key={row.name}>
                <th scope="row" className="mono">
                  {row.name}
                </th>
                {columns.map((id, index) => {
                  const cell = row.cells[index] ?? { state: 'missing' };
                  const from = cell.state === 'inherited' ? cell.from : id;
                  return (
                    <CompareCell
                      key={id}
                      id={id}
                      name={row.name}
                      secret={row.secret}
                      cell={cell}
                      local={localOf(from).find((one) => one.name === row.name)}
                    />
                  );
                })}
              </tr>
            ))}
          </tbody>
        </table>
        {!shown.length && (
          <p className={styles.nothing}>
            {rows.length ? t('No variables match.') : t('No variables yet')}
          </p>
        )}
      </div>
      <p className={styles.note}>
        {t(
          "Leaving a cell writes to that environment's file right away. Secret values only go to the encrypted store on this machine.",
        )}
      </p>
    </div>
  );
}

export function CompareLabel() {
  return (
    <>
      <Columns3 size={14} aria-hidden />
      <span className={styles.label}>{t('Compare environments')}</span>
    </>
  );
}
