import { Eye, EyeOff } from 'lucide-react';
import { type KeyboardEvent, useState } from 'react';
import { Cell, Table, TableRow } from '@/editor/Table';
import type { DotenvChoice, EnvValue } from '@/engine/api';
import { t } from '@/i18n';
import { useTree } from '@/state/tree';
import { IconButton } from '@/ui/Button';
import { Select } from '@/ui/Select';
import { Field, TextField } from '@/ui/TextField';
import { Checkbox } from '@/ui/Toggle';
import styles from './DotenvFields.module.css';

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
  const change = (index: number, some: Partial<EnvValue>) =>
    onChange({
      ...choice,
      variables: variables.map((row, at) => (at === index ? { ...row, ...some } : row)),
    });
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
          {variables.map((row, index) => (
            <TableRow
              key={index}
              index={index}
              name={row.name}
              onRemove={() => onChange({ ...choice, variables: variables.toSpliced(index, 1) })}
            >
              <Cell>
                <input
                  className={styles.input}
                  aria-label={t('Tên, dòng {row}', { row: index + 1 })}
                  value={row.name}
                  spellCheck={false}
                  autoComplete="off"
                  onChange={(event) => change(index, { name: event.target.value })}
                />
              </Cell>
              <Cell>
                <ValueInput
                  row={row}
                  index={index}
                  onChange={(value) => change(index, { value })}
                />
              </Cell>
              <Cell className={styles.secret}>
                <Checkbox
                  label={t('Giữ bí mật {name}', { name: row.name })}
                  hideLabel
                  checked={row.secret}
                  onChange={(secret) => change(index, { secret })}
                />
              </Cell>
            </TableRow>
          ))}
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

interface ValueProps {
  row: EnvValue;
  index: number;
  onChange: (value: string) => void;
}

function ValueInput({ row, index, onChange }: ValueProps) {
  const [shown, setShown] = useState(false);
  return (
    <div className={styles.value}>
      <input
        className={styles.input}
        aria-label={t('Giá trị, dòng {row}', { row: index + 1 })}
        type={row.secret && !shown ? 'password' : 'text'}
        value={row.value}
        spellCheck={false}
        autoComplete="off"
        onChange={(event) => onChange(event.target.value)}
      />
      {row.secret && (
        <IconButton
          label={shown ? t('Che giá trị') : t('Hiện giá trị')}
          icon={shown ? EyeOff : Eye}
          size="sm"
          onClick={() => setShown(!shown)}
        />
      )}
    </div>
  );
}
