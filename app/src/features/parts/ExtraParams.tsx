import { useRows } from '@/editor/rows';
import { Cell, Table, TableRow } from '@/editor/Table';
import { VariableField } from '@/editor/VariableField';
import type { JsonValue, VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import { Select } from '@/ui/Select';
import type { ExtraPlace } from './authTypes';
import styles from './ExtraParams.module.css';

/** A row as in the file, including fields the app does not use. */
interface Row {
  [name: string]: JsonValue;
}

interface Props {
  label: string;
  hint?: string | undefined;
  rows: JsonValue;
  places: readonly ExtraPlace[];
  /** Address of the table in the item being edited. */
  place: string;
  variables: VisibleVariable[];
  onChange: (rows: JsonValue) => void;
}

const text = (value: JsonValue | undefined) =>
  typeof value === 'string' ? value : value == null ? '' : JSON.stringify(value);

/** The table of extra parameters added to a token step, each row choosing where it goes. */
export function ExtraParams({ label, hint, rows, places, place, variables, onChange }: Props) {
  const usual = places[0] ?? 'request_body';
  const names: Record<ExtraPlace, string> = {
    request_url: 'URL',
    request_body: 'Body',
    request_header: 'Header',
  };
  const known = Array.isArray(rows)
    ? rows.filter(
        (row): row is Row => row !== null && typeof row === 'object' && !Array.isArray(row),
      )
    : [];
  const { list, update, remove, move } = useRows<Row>({
    rows: known,
    onChange,
    blank: () => ({ key: '', value: '', enabled: true, send_as: usual }),
  });
  const hasPlaces = places.length > 1;
  return (
    <section aria-label={label} className={styles.extras}>
      <h4 className={styles.title}>{label}</h4>
      {hint && <p className={styles.hint}>{hint}</p>}
      <Table
        label={label}
        columns={[t('Name'), t('Value'), ...(hasPlaces ? [t('Send in')] : [])]}
        onMove={move}
      >
        {list.map(({ key, row, extra }, index) => (
          <TableRow
            key={key}
            index={index}
            extra={extra}
            name={text(row.key)}
            enabled={row.enabled !== false}
            onToggle={(enabled) => update(index, { enabled })}
            onRemove={() => remove(index)}
          >
            {(['key', 'value'] as const).map((cell) => (
              <Cell key={cell}>
                <VariableField
                  plain
                  label={
                    cell === 'key'
                      ? t('Name, row {row}', { row: index + 1 })
                      : t('Value, row {row}', { row: index + 1 })
                  }
                  place={`${place}/${index}/${cell}`}
                  value={text(row[cell])}
                  onChange={(value) => update(index, { [cell]: value })}
                  variables={variables}
                  placeholder={extra ? (cell === 'key' ? t('Name') : t('Value')) : undefined}
                  dim={row.enabled === false}
                />
              </Cell>
            ))}
            {hasPlaces && (
              <Cell>
                {!extra && (
                  <Select
                    plain
                    size="sm"
                    label={t('Send in, row {row}', { row: index + 1 })}
                    value={places.find((one) => one === row.send_as) ?? usual}
                    options={places.map((value) => ({ value, label: names[value] }))}
                    onChange={(place) => update(index, { send_as: place })}
                  />
                )}
              </Cell>
            )}
          </TableRow>
        ))}
      </Table>
    </section>
  );
}
