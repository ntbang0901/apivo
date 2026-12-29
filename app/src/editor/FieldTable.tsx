import { CircleAlert } from 'lucide-react';
import type { ReactNode } from 'react';
import type { Field, VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import { blankField } from '@/state/blank';
import { Tooltip } from '@/ui/Tooltip';
import { fieldsAsText, pasteIntoName } from './bulk';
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
  /** Suggestions while typing a name. */
  names?: readonly string[];
  /** Suggestions while typing the value of a name. */
  valuesFor?: (name: string) => readonly string[] | undefined;
  /** Flaws in the name and value of an enabled row. */
  flawsOf?: (row: Field) => RowFlaws;
  /** Names are fixed and rows cannot be added or removed, like the `:id` segments of a URL. */
  fixed?: boolean;
  multiline?: boolean;
  /** Address of the table in the item being edited, for example `/headers`. */
  place?: string;
  /** What sits beside the table title. */
  tools?: ReactNode;
  /** An enabled row that still is not sent, so it shows faded. */
  isUnsent?: (row: Field) => boolean;
  /** A title different from `label`, because `label` is also the memory key. */
  title?: string;
  untitled?: boolean;
}

export interface RowFlaws {
  name: Flaw | null;
  value: Flaw | null;
  /** The whole row is not sent even though it is enabled. */
  unsent?: boolean;
  /** A hint beside the value cell, when the cell has no text to underline. */
  missing?: string | undefined;
}

const COLUMNS = () => [t('Key'), t('Value'), t('Description')];

/** A table of names and values, used for params, headers and forms. */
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
                label={t('Name, row {row}', { row: index + 1 })}
                place={placeOf(index, 'name')}
                value={row.name}
                onChange={(name) => update(index, { name })}
                variables={variables}
                suggestions={names}
                flaw={flaws?.name}
                struck={flaws?.unsent}
                placeholder={extra ? t('Key') : undefined}
                readOnly={fixed}
                dim={dim}
                onPasteText={(text) =>
                  !row.name &&
                  pasteIntoName(text, {
                    insert: (added) => insert(index, added, !row.value && !row.description),
                    keep: (name) => update(index, { name }),
                  })
                }
              />
            </Cell>
            <Cell>
              <VariableField
                plain
                label={t('Value, row {row}', { row: index + 1 })}
                place={placeOf(index, 'value')}
                value={row.value ?? ''}
                onChange={(value) => update(index, { value })}
                variables={variables}
                suggestions={valuesFor?.(row.name)}
                flaw={flaws?.value}
                struck={flaws?.unsent}
                placeholder={extra ? t('Value') : undefined}
                multiline={multiline}
                dim={dim}
              />
              {flaws?.missing && (
                <Tooltip content={flaws.missing}>
                  {/* biome-ignore lint/a11y/noNoninteractiveTabindex: so the hint can be read by keyboard */}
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
                aria-label={t('Description, row {row}', { row: index + 1 })}
                value={row.description}
                placeholder={extra ? t('Description') : undefined}
                onChange={(event) => update(index, { description: event.target.value })}
              />
            </Cell>
          </TableRow>
        );
      })}
    </Table>
  );
}
