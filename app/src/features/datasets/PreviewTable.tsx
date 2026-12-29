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

/** Unnamed columns used to get Vietnamese names, and a type forced then is still saved under them. */
const formerName = (name: string): string | undefined => {
  const number = /^column_(\d+)$/.exec(name)?.[1];
  if (number) return `cột_${number}`;
  return name === 'other_keys' ? 'khóa_khác' : undefined;
};

interface KindProps {
  name: string;
  /** The former name, when the forced type is saved under it. */
  former: string | undefined;
  kind: string;
  forced: ColumnKind | undefined;
  onForce: NonNullable<Props['onForce']>;
}

function KindSelect({ name, former, kind, forced, onForce }: KindProps) {
  return (
    <Select
      label={t('Type of column {name}', { name })}
      size="sm"
      plain
      value={forced ?? 'auto'}
      onChange={(next: Choice) => {
        if (former) onForce(former, null);
        onForce(name, next === 'auto' ? null : next);
      }}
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
  const savedUnder = (name: string) => {
    const former = formerName(name);
    const applies = former && !forced[name] && forced[former];
    // A file may have a real column of that name, and then the saved type is its own.
    return applies && !look.columns.some((column) => column.name === former) ? former : undefined;
  };
  return (
    <section className={styles.preview} aria-label={t('Preview')}>
      <table>
        <thead>
          <tr>
            {look.columns.map(({ name, kind }) => {
              const former = savedUnder(name);
              return (
                <th key={name}>
                  <span className={styles.column}>{name}</span>
                  {onForce && (
                    <KindSelect
                      name={name}
                      former={former}
                      kind={kind}
                      forced={forced[former ?? name]}
                      onForce={onForce}
                    />
                  )}
                </th>
              );
            })}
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
