import type { ReactNode } from 'react';
import { FieldTable, type RowFlaws } from '@/editor/FieldTable';
import { type Flaw, headerNameFlaw, headerValueFlaw } from '@/editor/flaws';
import { useGoTo } from '@/editor/place';
import type { Field, VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import type { Inherited } from '@/state/inherited';
import { openItem } from '@/state/tabs';
import { namedOr } from '@/ui/ItemName';
import { FlawNote } from './FlawNote';
import styles from './HeadersEditor.module.css';
import { HEADER_NAMES, headerValues, meantHeader } from './headerNames';
import { PresetTools } from './headerPresets/PresetTools';
import { ReadRow, ReadTable } from './ReadTable';

interface Props {
  rows: Field[];
  onChange: (rows: Field[]) => void;
  variables: VisibleVariable[];
  inherited: Inherited<Field>[];
  /** Why a header the user typed is not sent. `null` means it is sent. */
  ignored?: (name: string) => string | null;
  /** Lowercased names of typed rows that something else overrides when sending. */
  replaced?: ReadonlySet<string>;
  /** A button beside the table name, before the header preset buttons. */
  tools?: ReactNode;
  /** Below the table, after the notes about its rows. */
  below?: ReactNode;
}

export function HeadersEditor(props: Props) {
  const { rows, onChange, variables, inherited, ignored, replaced, tools, below } = props;
  const withUnsent = (row: Field): RowFlaws => ({
    ...flawsOf(row),
    unsent: replaced?.has(row.name.trim().toLowerCase()),
  });
  return (
    <>
      <FieldTable
        label={t('Headers')}
        place="/headers"
        rows={rows}
        onChange={onChange}
        variables={variables}
        names={HEADER_NAMES}
        valuesFor={headerValues}
        flawsOf={withUnsent}
        tools={
          <>
            {tools}
            <PresetTools rows={rows} onChange={onChange} variables={variables} />
          </>
        }
        {...(ignored && { isUnsent: (row: Field) => ignored(row.name) !== null })}
      />
      <Flaws rows={rows} onChange={onChange} />
      {ignored && <Unsent rows={rows} why={ignored} />}
      {below}
      {inherited.length > 0 && (
        <ReadTable
          title={t('Inherited')}
          hint={t('To change one only here, add a header with the same name to the table above.')}
        >
          {inherited.map(({ value, from }) => (
            <ReadRow
              key={`${from.id} ${value.name}`}
              name={value.name}
              value={value.value ?? ''}
              note={
                <button type="button" onClick={() => openItem(from.id)}>
                  {namedOr(from.name)}
                </button>
              }
            />
          ))}
        </ReadTable>
      )}
    </>
  );
}

function Unsent({ rows, why }: { rows: Field[]; why: (name: string) => string | null }) {
  const notes = rows.flatMap(({ name, enabled }, index) => {
    const reason = enabled ? why(name) : null;
    return reason ? [{ row: index + 1, name, reason }] : [];
  });
  return notes.map(({ row, name, reason }) => (
    <p key={row} className={styles.unsent}>
      {t('Row {row}', { row })}, {name}: {reason}
    </p>
  ));
}

const flawsOf = ({ name, value }: Field): RowFlaws => ({
  name: name.trim() || !value ? (headerNameFlaw(name) ?? misspelt(name)) : nameless(),
  value: headerValueFlaw(value ?? ''),
});

function misspelt(name: string): Flaw | null {
  const meant = meantHeader(name);
  const text = meant && t('This name is very close to {name}. Is it a typo?', { name: meant });
  return text ? { from: 0, to: name.length, text, fixed: meant } : null;
}

const nameless = (): Flaw => ({
  from: 0,
  to: 0,
  text: t('This row has a value but no header name.'),
  fixed: null,
});

function Flaws({ rows, onChange }: Pick<Props, 'rows' | 'onChange'>) {
  const goTo = useGoTo();
  const notes = rows.flatMap((row, index) => {
    if (!row.enabled) return [];
    const flaws = flawsOf(row);
    return (['name', 'value'] as const).flatMap((field) => {
      const flaw = flaws[field];
      return flaw
        ? [
            <FlawNote
              key={`${index} ${field}`}
              place={t('Row {row}', { row: index + 1 })}
              flaw={flaw}
              onFix={(fixed) => {
                onChange(rows.with(index, { ...row, [field]: fixed }));
                goTo(`/headers/${index}/${field}`, fixed.length);
              }}
            />,
          ]
        : [];
    });
  });
  // Grouped into one block so notes stay together even where the container spaces tables apart.
  return notes.length > 0 && <div>{notes}</div>;
}
