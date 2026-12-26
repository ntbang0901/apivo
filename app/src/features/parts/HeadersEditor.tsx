import { FieldTable, type RowFlaws } from '@/editor/FieldTable';
import { headerNameFlaw, headerValueFlaw } from '@/editor/flaws';
import type { Field, VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import type { Inherited } from '@/state/inherited';
import { openItem } from '@/state/tabs';
import { namedOr } from '@/ui/ItemName';
import { FlawNote } from './FlawNote';
import { HEADER_NAMES, headerValues } from './headerNames';
import { PresetTools } from './headerPresets/PresetTools';
import { ReadRow, ReadTable } from './ReadTable';

interface Props {
  rows: Field[];
  onChange: (rows: Field[]) => void;
  variables: VisibleVariable[];
  inherited: Inherited<Field>[];
}

export function HeadersEditor({ rows, onChange, variables, inherited }: Props) {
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
        flawsOf={flawsOf}
        tools={<PresetTools rows={rows} onChange={onChange} variables={variables} />}
      />
      <Flaws rows={rows} onChange={onChange} />
      {inherited.length > 0 && (
        <ReadTable
          title={t('Nhận từ cấp trên')}
          hint={t('Muốn đổi cho riêng chỗ này, ghi một header trùng tên ở bảng trên.')}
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

const flawsOf = ({ name, value }: Field): RowFlaws => ({
  name: headerNameFlaw(name),
  value: headerValueFlaw(value ?? ''),
});

function Flaws({ rows, onChange }: Pick<Props, 'rows' | 'onChange'>) {
  const notes = rows.flatMap((row, index) => {
    if (!row.enabled) return [];
    const flaws = flawsOf(row);
    return (['name', 'value'] as const).flatMap((field) => {
      const flaw = flaws[field];
      return flaw
        ? [
            <FlawNote
              key={`${index} ${field}`}
              place={t('Dòng {row}', { row: index + 1 })}
              flaw={flaw}
              onFix={(fixed) => onChange(rows.with(index, { ...row, [field]: fixed }))}
            />,
          ]
        : [];
    });
  });
  // Gom vào một khối để các dòng nhắc đứng liền nhau, dù nơi chứa giãn cách các bảng.
  return notes.length > 0 && <div>{notes}</div>;
}
