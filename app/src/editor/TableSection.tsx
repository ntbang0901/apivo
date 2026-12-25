import { AlignJustify, TableProperties } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import type { VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import { useMemory } from '@/state/memory';
import { IconButton } from '@/ui/Button';
import type { TextFormat } from './bulk';
import { CodeEditor } from './CodeEditor';
import { useRevealWithin } from './place';
import styles from './TableSection.module.css';

interface Props<R> {
  /** Tên của bảng: Params, Headers… Cũng là khóa để nhớ bảng đang ở dạng chữ hay dạng dòng. */
  label: string;
  rows: R[];
  onChange: (rows: R[]) => void;
  variables: VisibleVariable[];
  /** Thiếu thì bảng chỉ sửa được theo từng dòng. */
  format?: TextFormat<R> | undefined;
  /** Địa chỉ của bảng trong phần tử đang sửa. */
  place?: string | undefined;
  /** Phần nằm cạnh tiêu đề của bảng. */
  tools?: ReactNode;
  /** Bảng ở dạng từng dòng. */
  children: ReactNode;
}

/** Khung của một bảng: tiêu đề, và nút đổi giữa sửa theo từng dòng với sửa dưới dạng chữ. */
export function TableSection<R>(props: Props<R>) {
  const { label, format, place, tools, children } = props;
  const [bulk, setBulk] = useMemory(`bulk ${label}`, false, 'app');
  // Dạng chữ không cho biết đoạn nào thuộc dòng nào, nên phải về dạng từng dòng.
  useRevealWithin(place, () => setBulk(false));
  return (
    <section aria-label={label} className={styles.section}>
      <header className={styles.header}>
        <h3 className={styles.title}>{label}</h3>
        {tools}
        {format && (
          <IconButton
            label={bulk ? t('Sửa theo từng dòng') : t('Sửa dưới dạng chữ')}
            icon={bulk ? TableProperties : AlignJustify}
            size="sm"
            className={styles.bulk}
            onClick={() => setBulk(!bulk)}
          />
        )}
      </header>
      {bulk && format ? <AsText {...props} format={format} /> : children}
    </section>
  );
}

function AsText<R>({
  label,
  rows,
  onChange,
  variables,
  format,
}: Props<R> & { format: TextFormat<R> }) {
  const text = format.write(rows);
  const [typed, setTyped] = useState(text);
  // Chữ đang gõ dở như `a:` hay `//` đọc ra bảng rồi viết lại thì khác đi. Chừng nào nó còn nói đúng
  // bảng đang có thì phải để nguyên, không thì chữ đổi ngay dưới con trỏ.
  const isCurrent = format.write(format.read(typed, rows)) === text;
  return (
    <CodeEditor
      label={t('{table} dưới dạng chữ', { table: label })}
      value={isCurrent ? typed : text}
      onChange={(next) => {
        setTyped(next);
        onChange(format.read(next, rows));
      }}
      variables={variables}
      placeholder={t('Tên: giá trị\n// Dòng có hai gạch ở đầu là đang tắt')}
      fit
      className={styles.text}
    />
  );
}
