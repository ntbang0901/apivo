import type { KeyboardEvent } from 'react';
import { Table } from '@/editor/Table';
import type { DotenvChoice } from '@/engine/api';
import { t } from '@/i18n';
import { useTree } from '@/state/tree';
import { Select } from '@/ui/Select';
import { Field, TextField } from '@/ui/TextField';
import { Checkbox } from '@/ui/Toggle';
import styles from './DotenvFields.module.css';
import { EnvRows } from './EnvRows';

interface Props {
  choice: DotenvChoice;
  /** Thiếu khi kéo thả hay dán, vì lúc đó app không biết file nằm ở đâu. */
  path: string | null;
  onChange: (choice: DotenvChoice) => void;
}

/** Giá trị trong file `.env`, sửa được trước khi nhập. */
export function DotenvFields({ choice, path, onChange }: Props) {
  const { environments, nodes } = useTree();
  const { name, into, variables, watch } = choice;
  const target = (id: string | null) => {
    const { into: _, ...rest } = choice;
    onChange(id ? { ...rest, into: id } : rest);
  };
  // Enter trong bảng là sửa xong một ô, không phải bấm nút Nhập.
  const holdEnter = (event: KeyboardEvent) => {
    if (event.key === 'Enter' && event.target instanceof HTMLInputElement) event.preventDefault();
  };
  return (
    <div className={styles.fields}>
      <div className={styles.target}>
        <Field id="import-into" label={t('Đưa vào môi trường')}>
          <Select<string | null>
            id="import-into"
            label={t('Đưa vào môi trường')}
            value={into ?? null}
            options={[
              { value: null, label: t('Môi trường mới') },
              ...environments.map((id) => ({ value: id, label: nodes[id]?.name ?? id })),
            ]}
            onChange={target}
          />
        </Field>
        {!into && (
          <TextField
            label={t('Tên môi trường mới')}
            value={name}
            onChange={(next) => onChange({ ...choice, name: next })}
          />
        )}
      </div>
      <p className={styles.promise}>
        {t(
          'Giá trị chỉ được lưu trên máy này. File của workspace chỉ ghi tên biến, không ghi giá trị.',
        )}
      </p>
      {/* biome-ignore lint/a11y/noStaticElementInteractions: chỉ chặn Enter của các ô bên trong */}
      <div onKeyDown={holdEnter}>
        <Table label={t('Biến trong file')} columns={[t('Tên'), t('Giá trị'), t('Bí mật')]}>
          <EnvRows
            variables={variables}
            onChange={(next) => onChange({ ...choice, variables: next })}
          />
        </Table>
      </div>
      {path ? (
        <Checkbox
          label={t('Theo dõi file này, báo khi nó đổi')}
          checked={watch}
          onChange={(next) => onChange({ ...choice, watch: next })}
        />
      ) : (
        <p className={styles.hint}>
          {t(
            'Muốn app báo khi file đổi thì nhập bằng nút Chọn file, vì kéo thả hay dán không cho biết file nằm ở đâu.',
          )}
        </p>
      )}
    </div>
  );
}
