import type { ColumnKind, DatasetLook } from '@/engine/api';
import { t } from '@/i18n';
import { Select } from '@/ui/Select';
import styles from './AddSourceDialog.module.css';
import { kindName } from './words';

const SHOWN = 20;

interface Props {
  look: DatasetLook;
  /** Kiểu người dùng ép cho từng cột. */
  forced?: Record<string, ColumnKind>;
  /** Thiếu thì chỉ xem, không đổi kiểu cột được. */
  onForce?: (column: string, kind: ColumnKind | null) => void;
  shown?: number;
}

const text = (cell: unknown): string =>
  cell === null || cell === undefined
    ? 'NULL'
    : typeof cell === 'object'
      ? JSON.stringify(cell)
      : String(cell);

/** Vài dòng đầu đúng như sẽ nạp, để thấy ngay cách đọc sai. */
export function PreviewTable({ look, forced = {}, onForce, shown = SHOWN }: Props) {
  return (
    <section className={styles.preview} aria-label={t('Xem trước')}>
      <table>
        <thead>
          <tr>
            {look.columns.map(({ name, kind }) => (
              <th key={name}>
                <span className={styles.column}>{name}</span>
                {onForce && (
                  <Select<ColumnKind | 'auto'>
                    label={t('Kiểu của cột {name}', { name })}
                    size="sm"
                    plain
                    value={forced[name] ?? 'auto'}
                    onChange={(next) => onForce(name, next === 'auto' ? null : next)}
                    display={forced[name] ? undefined : kindName(kind)}
                    options={[
                      { value: 'auto', label: t('Tự đoán') },
                      { value: 'text', label: kindName('text') },
                      { value: 'number', label: kindName('number') },
                      { value: 'boolean', label: kindName('boolean') },
                    ]}
                  />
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
