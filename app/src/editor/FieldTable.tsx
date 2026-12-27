import { CircleAlert } from 'lucide-react';
import type { ReactNode } from 'react';
import type { Field, VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import { blankField } from '@/state/blank';
import { Tooltip } from '@/ui/Tooltip';
import { fieldsAsText, rowsFromPaste } from './bulk';
import styles from './FieldTable.module.css';
import type { Flaw } from './flaws';
import { PlacedInput } from './place';
import { useRows } from './rows';
import { Cell, Table, TableRow } from './Table';
import { TableSection } from './TableSection';
import { VariableField } from './VariableField';

interface Props {
  label: string;
  rows: Field[];
  onChange: (rows: Field[]) => void;
  variables: VisibleVariable[];
  /** Gợi ý khi gõ tên. */
  names?: readonly string[];
  /** Gợi ý khi gõ giá trị của một tên. */
  valuesFor?: (name: string) => readonly string[] | undefined;
  /** Chỗ hỏng trong tên và trong giá trị của một dòng đang bật. */
  flawsOf?: (row: Field) => RowFlaws;
  /** Tên cố định và không thêm bớt được, như các đoạn `:id` của URL. */
  fixed?: boolean;
  multiline?: boolean;
  /** Địa chỉ của bảng trong phần tử đang sửa, ví dụ `/headers`. */
  place?: string;
  /** Phần nằm cạnh tiêu đề của bảng. */
  tools?: ReactNode;
  /** Dòng đang bật mà vẫn không được gửi, nên hiện mờ. */
  isUnsent?: (row: Field) => boolean;
  /** Tiêu đề khác với `label`, vì `label` còn là khóa nhớ. */
  title?: string;
  untitled?: boolean;
}

export interface RowFlaws {
  name: Flaw | null;
  value: Flaw | null;
  /** Cả dòng không được gửi đi, dù đang bật. */
  unsent?: boolean;
  /** Lời nhắc cạnh ô giá trị, khi ô không có chữ nào để khoanh. */
  missing?: string | undefined;
}

const COLUMNS = () => [t('Tên§cột'), t('Giá trị'), t('Mô tả')];

/** Bảng tên và giá trị, dùng cho param, header và form. */
export function FieldTable(props: Props) {
  return (
    <TableSection {...props} format={props.fixed ? undefined : fieldsAsText}>
      <Rows {...props} />
    </TableSection>
  );
}

function Rows({
  label,
  rows,
  onChange,
  variables,
  names,
  valuesFor,
  flawsOf,
  fixed = false,
  multiline = false,
  place,
  isUnsent,
}: Props) {
  const placeOf = (index: number, cell: string) => place && `${place}/${index}/${cell}`;
  const { list, update, remove, insert, move } = useRows({
    rows,
    onChange,
    blank: blankField,
    fixed,
  });
  const on = rows.filter((row) => row.enabled).length;
  const all = !fixed &&
    rows.length > 0 && {
      checked: on === rows.length,
      mixed: on > 0 && on < rows.length,
      onToggle: (enabled: boolean) => onChange(rows.map((row) => ({ ...row, enabled }))),
    };
  return (
    <Table
      label={label}
      columns={COLUMNS()}
      onMove={fixed ? undefined : move}
      all={all || undefined}
    >
      {list.map(({ key, row, extra }, index) => {
        const flaws = row.enabled ? flawsOf?.(row) : undefined;
        const dim = !row.enabled || isUnsent?.(row);
        return (
          <TableRow
            key={key}
            index={index}
            extra={extra}
            name={row.name}
            enabled={fixed ? undefined : row.enabled}
            onToggle={(enabled) => update(index, { enabled })}
            onRemove={fixed ? undefined : () => remove(index)}
          >
            <Cell>
              <VariableField
                plain
                label={t('Tên, dòng {row}', { row: index + 1 })}
                place={placeOf(index, 'name')}
                value={row.name}
                onChange={(name) => update(index, { name })}
                variables={variables}
                suggestions={names}
                flaw={flaws?.name}
                struck={flaws?.unsent}
                placeholder={extra ? t('Tên§cột') : undefined}
                readOnly={fixed}
                dim={dim}
                onPasteText={(text) => {
                  if (row.name) return false;
                  const pasted = rowsFromPaste(text);
                  if (pasted) insert(index, pasted);
                  // Ô một dòng bỏ mất dấu xuống dòng khi dán; giữ nguyên văn để còn chuyển sang
                  // raw được.
                  else if (text.includes('\n')) update(index, { name: text });
                  else return false;
                  return true;
                }}
              />
            </Cell>
            <Cell>
              <VariableField
                plain
                label={t('Giá trị, dòng {row}', { row: index + 1 })}
                place={placeOf(index, 'value')}
                value={row.value ?? ''}
                onChange={(value) => update(index, { value })}
                variables={variables}
                suggestions={valuesFor?.(row.name)}
                flaw={flaws?.value}
                struck={flaws?.unsent}
                placeholder={extra ? t('Giá trị') : undefined}
                multiline={multiline}
                dim={dim}
              />
              {flaws?.missing && (
                <Tooltip content={flaws.missing}>
                  {/* biome-ignore lint/a11y/noNoninteractiveTabindex: để lời nhắc đọc được bằng bàn phím */}
                  <span tabIndex={0} className={styles.missing}>
                    <CircleAlert size={14} strokeWidth={1.2} absoluteStrokeWidth aria-hidden />
                    <span className="sr-only">{flaws.missing}</span>
                  </span>
                </Tooltip>
              )}
            </Cell>
            <Cell>
              <PlacedInput
                place={placeOf(index, 'description')}
                className={styles.description}
                aria-label={t('Mô tả, dòng {row}', { row: index + 1 })}
                value={row.description}
                placeholder={extra ? t('Mô tả') : undefined}
                onChange={(event) => update(index, { description: event.target.value })}
              />
            </Cell>
          </TableRow>
        );
      })}
    </Table>
  );
}
