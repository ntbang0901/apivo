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

/** Mọi môi trường cạnh nhau, để thấy ngay biến nào có ở nơi này mà thiếu ở nơi kia. */
export function CompareTab() {
  const { environments, nodes } = useTree();
  const [hidden, setHidden] = useMemory('compareHidden', NONE);
  const [query, setQuery] = useState('');
  const [onlyMissing, setOnlyMissing] = useState(false);
  const [added, setAdded] = useState<string[]>([]);
  // Cột đang ẩn vẫn có thể là nơi mà cột đang hiện lấy thêm biến.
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
        title={t('Chưa có môi trường')}
        actions={
          <Button icon={Plus} onClick={() => void addEnvironment()}>
            {t('Tạo môi trường')}
          </Button>
        }
      >
        {t('Mỗi môi trường giữ một bộ giá trị, ví dụ địa chỉ server khi thử và khi chạy thật.')}
      </EmptyState>
    );
  }
  const add = async () => {
    const name = await ask({
      title: t('Thêm biến'),
      label: t('Tên biến'),
      initial: '',
      submitLabel: t('Thêm'),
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
          label={t('Tìm biến')}
          value={query}
          onChange={setQuery}
          className={styles.search}
        />
        <Checkbox
          label={
            missing
              ? t('Chỉ biến còn thiếu ({count})', { count: formatNumber(missing) })
              : t('Chỉ biến còn thiếu')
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
            {t('Cột')}
          </Button>
        </Menu>
        <Button size="sm" icon={Plus} onClick={() => void add()}>
          {t('Thêm biến')}
        </Button>
      </header>
      <div className={styles.scroll}>
        <table className={styles.table} aria-label={t('So sánh các môi trường')}>
          <thead>
            <tr>
              <th scope="col">{t('Tên')}</th>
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
            {rows.length ? t('Không có biến nào như vậy.') : t('Chưa có biến nào')}
          </p>
        )}
      </div>
      <p className={styles.note}>
        {t(
          'Sửa xong một ô là ghi ngay vào file của môi trường đó. Giá trị bí mật chỉ vào kho mã hóa của máy này.',
        )}
      </p>
    </div>
  );
}

export function CompareLabel() {
  return (
    <>
      <Columns3 size={14} aria-hidden />
      <span className={styles.label}>{t('So sánh môi trường')}</span>
    </>
  );
}
