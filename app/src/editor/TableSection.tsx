import { TableProperties, TextAlignStart } from 'lucide-react';
import { type ReactNode, useEffect, useRef, useState } from 'react';
import type { VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import { useMemory } from '@/state/memory';
import type { TextFormat } from './bulk';
import { CodeEditor } from './CodeEditor';
import { useRevealWithin } from './place';
import { HeadTool } from './Table';
import styles from './TableSection.module.css';

interface Props<R> {
  /** Tên của bảng: Params, Headers… Cũng là khóa để nhớ bảng đang ở dạng chữ hay dạng dòng. */
  label: string;
  /** Chữ trên tiêu đề khi khác `label`. */
  title?: string | undefined;
  /** Không vẽ tiêu đề, khi ngay phía trên đã nói bảng này là gì. */
  untitled?: boolean | undefined;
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
  const { label, title = label, untitled, format, place, tools, children } = props;
  const [bulk, setBulk] = useMemory(`bulk ${label}`, false, 'app');
  // Dạng chữ không cho biết đoạn nào thuộc dòng nào, nên phải về dạng từng dòng.
  useRevealWithin(place, () => setBulk(false));
  const button = useRef<HTMLButtonElement>(null);
  const pressed = useRef(false);
  // Hai dạng đặt nút ở hai chỗ, nên nút vừa bấm bằng bàn phím biến mất cùng con trỏ.
  // biome-ignore lint/correctness/useExhaustiveDependencies: chỉ xét đúng lúc đổi dạng
  useEffect(() => {
    if (pressed.current) button.current?.focus();
    pressed.current = false;
  }, [bulk]);
  const toggle = format && (
    <button
      ref={button}
      type="button"
      className={styles.bulk}
      onClick={(event) => {
        pressed.current = document.activeElement === event.currentTarget;
        setBulk(!bulk);
      }}
    >
      {bulk ? <TableProperties {...ICON} aria-hidden /> : <TextAlignStart {...ICON} aria-hidden />}
      <span className={styles.bulkName}>{bulk ? t('Sửa theo từng dòng') : t('Sửa hàng loạt')}</span>
    </button>
  );
  return (
    <section aria-label={title} className={styles.section}>
      {!untitled && (
        <header className={styles.header}>
          <h3 className={styles.title}>{title}</h3>
          {tools}
        </header>
      )}
      {bulk && format ? (
        <div className={styles.loat}>
          <div className={styles.loatHead}>
            <span>{t('Mỗi dòng một cặp tên: giá trị. Thêm // ở đầu để tắt dòng.')}</span>
            {toggle}
          </div>
          <AsText {...props} format={format} />
        </div>
      ) : (
        <HeadTool value={toggle}>{children}</HeadTool>
      )}
    </section>
  );
}

const ICON = { size: 14, strokeWidth: 1.2, absoluteStrokeWidth: true };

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
