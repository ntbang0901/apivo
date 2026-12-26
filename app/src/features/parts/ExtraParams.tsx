import { useRows } from '@/editor/rows';
import { Cell, Table, TableRow } from '@/editor/Table';
import { VariableField } from '@/editor/VariableField';
import type { JsonValue, VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import { Select } from '@/ui/Select';
import type { ExtraPlace } from './authTypes';
import styles from './ExtraParams.module.css';

/** Một dòng như trong file, gồm cả những ô mà app không dùng tới. */
interface Row {
  [name: string]: JsonValue;
}

interface Props {
  label: string;
  hint?: string | undefined;
  rows: JsonValue;
  places: readonly ExtraPlace[];
  /** Địa chỉ của bảng trong phần tử đang sửa. */
  place: string;
  variables: VisibleVariable[];
  onChange: (rows: JsonValue) => void;
}

const text = (value: JsonValue | undefined) =>
  typeof value === 'string' ? value : value == null ? '' : JSON.stringify(value);

/** Bảng tham số tự thêm vào một bước lấy token, mỗi dòng chọn được chỗ gửi. */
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
        columns={[t('Tên'), t('Giá trị'), ...(hasPlaces ? [t('Gửi trong')] : [])]}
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
                      ? t('Tên, dòng {row}', { row: index + 1 })
                      : t('Giá trị, dòng {row}', { row: index + 1 })
                  }
                  place={`${place}/${index}/${cell}`}
                  value={text(row[cell])}
                  onChange={(value) => update(index, { [cell]: value })}
                  variables={variables}
                  placeholder={extra ? (cell === 'key' ? t('Tên') : t('Giá trị')) : undefined}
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
                    label={t('Gửi trong, dòng {row}', { row: index + 1 })}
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
