import type { VariableDoc } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { useDocs } from '@/state/docs';
import { useLocalValues, valueText } from '@/state/localValues';
import { attempt } from './items';
import { ReadRow, ReadTable } from './ReadTable';

interface Props {
  scope: string;
  rows: VariableDoc[];
  onAdd: (row: VariableDoc) => void;
}

/** Biến do script hay người dùng đặt mà file chưa khai báo, nên người khác tải file về sẽ thiếu. */
export function LocalOnly({ scope, rows, onAdd }: Props) {
  const saved = useDocs(({ docs }) => docs[scope]?.saved?.doc);
  const inFile = saved && 'variables' in saved ? saved.variables : [];
  // Dòng vừa đổi tên mà chưa lưu thì tên cũ vẫn còn trong file.
  const declared = new Set([...rows, ...inFile].map(({ name }) => name));
  const list = useLocalValues(scope).filter(({ name, removed }) => !removed && !declared.has(name));
  if (!list.length) return null;
  const forget = (name: string) =>
    attempt(t('Chưa bỏ được giá trị riêng'), () => call('variables.forget', { scope, name }));
  const keep = ({ name, value, secret }: (typeof list)[number]) => {
    onAdd({ name, value: secret ? null : value, description: '', secret, enabled: true });
    if (!secret) void forget(name);
  };
  return (
    <ReadTable
      title={t('Chỉ có trên máy này')}
      hint={t('File chưa khai báo các biến này. Ai lấy workspace qua Git thì không có chúng.')}
    >
      {list.map((one) => (
        <ReadRow
          key={one.name}
          name={one.name}
          value={one.secret ? '••••••' : valueText(one.value)}
          note={
            <>
              <button type="button" onClick={() => keep(one)}>
                {one.secret ? t('Khai báo tên trong file') : t('Ghi vào file')}
              </button>{' '}
              <button type="button" onClick={() => void forget(one.name)}>
                {t('Bỏ')}
              </button>
            </>
          }
        />
      ))}
    </ReadTable>
  );
}
