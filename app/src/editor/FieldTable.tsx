import { AlignJustify, TableProperties } from 'lucide-react';
import type { ReactNode } from 'react';
import type { Field, VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import { blankField } from '@/state/blank';
import { useMemory } from '@/state/memory';
import { IconButton } from '@/ui/Button';
import { fromBulk, rowsFromPaste, toBulk } from './bulk';
import { CodeEditor } from './CodeEditor';
import styles from './FieldTable.module.css';
import { useRows } from './rows';
import { Cell, Table, TableRow } from './Table';
import { VariableField } from './VariableField';

interface Props {
  /** Tên của bảng: Params, Headers… Cũng là khóa để nhớ bảng đang ở dạng chữ hay dạng dòng. */
  label: string;
  rows: Field[];
  onChange: (rows: Field[]) => void;
  variables: VisibleVariable[];
  /** Gợi ý khi gõ tên. */
  names?: readonly string[];
  /** Gợi ý khi gõ giá trị của một tên. */
  valuesFor?: (name: string) => readonly string[] | undefined;
  /** Tên cố định và không thêm bớt được, như các đoạn `:id` của URL. */
  fixed?: boolean;
  multiline?: boolean;
  /** Phần nằm cạnh tiêu đề của bảng. */
  tools?: ReactNode;
}

const COLUMNS = () => [t('Tên'), t('Giá trị'), t('Mô tả')];

/** Bảng tên và giá trị, dùng cho param, header và form. */
export function FieldTable(props: Props) {
  const { label, rows, onChange, variables, fixed = false, tools } = props;
  const [bulk, setBulk] = useMemory(`bulk ${label}`, false, 'app');
  const asText = bulk && !fixed;
  return (
    <section aria-label={label} className={styles.section}>
      <header className={styles.header}>
        <h3 className={styles.title}>{label}</h3>
        {tools}
        {!fixed && (
          <IconButton
            label={bulk ? t('Sửa theo từng dòng') : t('Sửa dưới dạng chữ')}
            icon={bulk ? TableProperties : AlignJustify}
            size="sm"
            className={styles.bulk}
            onClick={() => setBulk(!bulk)}
          />
        )}
      </header>
      {asText ? (
        <CodeEditor
          label={t('{table} dưới dạng chữ', { table: label })}
          value={toBulk(rows)}
          onChange={(text) => onChange(fromBulk(text, rows))}
          variables={variables}
          placeholder={t('Tên: giá trị\n// Dòng có hai gạch ở đầu là đang tắt')}
          fit
          className={styles.text}
        />
      ) : (
        <Rows {...props} />
      )}
    </section>
  );
}

function Rows({
  label,
  rows,
  onChange,
  variables,
  names,
  valuesFor,
  fixed = false,
  multiline = false,
}: Props) {
  const { list, update, remove, insert, move } = useRows({
    rows,
    onChange,
    blank: blankField,
    fixed,
  });
  return (
    <Table label={label} columns={COLUMNS()} onMove={fixed ? undefined : move}>
      {list.map(({ key, row, extra }, index) => (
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
              value={row.name}
              onChange={(name) => update(index, { name })}
              variables={variables}
              suggestions={names}
              placeholder={extra ? t('Tên') : undefined}
              readOnly={fixed}
              dim={!row.enabled}
              onPasteText={(text) => {
                const pasted = row.name ? null : rowsFromPaste(text);
                if (pasted) insert(index, pasted);
                return pasted !== null;
              }}
            />
          </Cell>
          <Cell>
            <VariableField
              plain
              label={t('Giá trị, dòng {row}', { row: index + 1 })}
              value={row.value ?? ''}
              onChange={(value) => update(index, { value })}
              variables={variables}
              suggestions={valuesFor?.(row.name)}
              placeholder={extra ? t('Giá trị') : undefined}
              multiline={multiline}
              dim={!row.enabled}
            />
          </Cell>
          <Cell>
            <input
              className={styles.description}
              aria-label={t('Mô tả, dòng {row}', { row: index + 1 })}
              value={row.description}
              placeholder={extra ? t('Mô tả') : undefined}
              onChange={(event) => update(index, { description: event.target.value })}
            />
          </Cell>
        </TableRow>
      ))}
    </Table>
  );
}
