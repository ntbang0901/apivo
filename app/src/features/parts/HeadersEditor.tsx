import { FieldTable } from '@/editor/FieldTable';
import type { Field, VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import type { Inherited } from '@/state/inherited';
import { openItem } from '@/state/tabs';
import { HEADER_NAMES, headerValues } from './headerNames';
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
      />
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
                  {from.name}
                </button>
              }
            />
          ))}
        </ReadTable>
      )}
    </>
  );
}
