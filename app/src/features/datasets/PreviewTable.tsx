import type { ColumnKind, DatasetLook } from '@/engine/api';
import { t } from '@/i18n';
import { Select } from '@/ui/Select';
import styles from './AddSourceDialog.module.css';
import { kindName } from './words';

const SHOWN = 20;

interface Props {
  look: DatasetLook;
  /** The type the user forces on each column. */
  forced?: Record<string, ColumnKind>;
  /** Without it the column types are view only. */
  onForce?: (column: string, kind: ColumnKind | null) => void;
  shown?: number;
}

const text = (cell: unknown): string =>
  cell === null || cell === undefined
    ? 'NULL'
    : typeof cell === 'object'
      ? JSON.stringify(cell)
      : String(cell);

type Choice = ColumnKind | 'auto';

interface KindProps {
  name: string;
  kind: string;
  forced: ColumnKind | undefined;
  onForce: NonNullable<Props['onForce']>;
}

function KindSelect({ name, kind, forced, onForce }: KindProps) {
  return (
    <Select
      label={t('Type of column {name}', { name })}
      size="sm"
      plain
      value={forced ?? 'auto'}
      onChange={(next: Choice) => onForce(name, next === 'auto' ? null : next)}
      display={forced ? undefined : kindName(kind)}
      options={[
        { value: 'auto', label: t('Detect') },
        { value: 'text', label: kindName('text') },
        { value: 'number', label: kindName('number') },
        { value: 'boolean', label: kindName('boolean') },
      ]}
    />
  );
}

/** The first rows exactly as they will load, so a wrong reading is visible at once. */
export function PreviewTable({ look, forced = {}, onForce, shown = SHOWN }: Props) {
  return (
    <section className={styles.preview} aria-label={t('Preview')}>
      <table>
        <thead>
          <tr>
            {look.columns.map(({ name, kind }) => (
              <th key={name}>
                <span className={styles.column}>{name}</span>
                {onForce && (
                  <KindSelect name={name} kind={kind} forced={forced[name]} onForce={onForce} />
                )}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {look.rows.slice(0, shown).map((row, at) => (
            <tr key={at}>
              {look.columns.map(({ name }, column) => (
                <td key={name} data-null={row[column] === null || row[column] === undefined}>
                  {text(row[column])}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}
