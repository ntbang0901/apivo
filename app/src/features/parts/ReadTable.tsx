import clsx from 'clsx';
import { ClipboardCopy, Copy, Eye, EyeOff } from 'lucide-react';
import { createContext, type ReactNode, use, useState } from 'react';
import { useColumns } from '@/editor/columns';
import { t } from '@/i18n';
import { IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { LongText } from '@/ui/LongText';
import { Checkbox } from '@/ui/Toggle';
import { ShowSecrets } from './Masked';
import styles from './ReadTable.module.css';

/** Cookie hay token dài cả nghìn ký tự không được đẩy các dòng khác ra khỏi màn hình. */
const LONG = 400;

interface TableProps {
  title?: string | undefined;
  hint?: ReactNode;
  /** Chỉ có tên và giá trị, cho bảng không nằm dưới một bảng sửa được. */
  bare?: boolean;
  /** Chỉ đọc tên vùng, không vẽ tiêu đề. */
  hideTitle?: boolean;
  /** Dòng cao và chữ như bảng sửa được nằm ngay phía trên, cả bảng hiện mờ. */
  aligned?: boolean;
  children: ReactNode;
}

const BareContext = createContext(false);

/** Bảng chỉ đọc: tên, giá trị và ghi chú. Các cột thẳng hàng với bảng sửa được nằm phía trên. */
export function ReadTable(props: TableProps) {
  const { title, hint, bare = false, hideTitle, aligned, children } = props;
  const { style } = useColumns(bare ? 2 : 3);
  return (
    <section aria-label={title} className={styles.section}>
      {title && !hideTitle && <h3 className={styles.title}>{title}</h3>}
      {hint && <p className={styles.hint}>{hint}</p>}
      <BareContext value={bare}>
        <div
          className={clsx(styles.table, bare && styles.bare, aligned && styles.aligned)}
          style={style}
        >
          {children}
        </div>
      </BareContext>
    </section>
  );
}

interface RowProps {
  name: ReactNode;
  value: string;
  /** Che giá trị tới khi người dùng bấm xem, phòng khi đang chia sẻ màn hình. */
  secret?: boolean;
  note?: ReactNode;
  /** Tên viết thành chữ. Có thì chép được cả dòng `tên: giá trị`. */
  line?: string;
  dim?: boolean;
  /** Đang tắt: mờ đi mà không gạch. */
  faded?: boolean;
  /** Số thứ tự của dòng, cho menu chuột phải đặt chung trên cả bảng. */
  index?: number;
  /** Có thì dòng bật tắt được. */
  toggle?: { checked: boolean; label: string; onChange: (checked: boolean) => void };
}

export function ReadRow({
  name,
  value,
  secret: isSecret = false,
  note,
  line,
  dim = false,
  faded = false,
  index,
  toggle,
}: RowProps) {
  const bare = use(BareContext);
  const secret = !use(ShowSecrets) && isSecret;
  const [shown, setShown] = useState(false);
  return (
    <div className={clsx(styles.row, dim && styles.dim, faded && styles.faded)} data-row={index}>
      {!bare && <span className={styles.lead}>{toggle && <Checkbox hideLabel {...toggle} />}</span>}
      <div className={styles.cells}>
        <span className={clsx(styles.name, 'selectable')}>{name}</span>
        <span className={styles.value}>
          <span className={clsx(styles.text, 'selectable')}>
            {secret && !shown ? (
              <span className={styles.masked}>••••••••</span>
            ) : (
              <LongText text={value} limit={LONG} />
            )}
          </span>
          {secret && (
            <IconButton
              label={shown ? t('Che giá trị') : t('Hiện giá trị')}
              icon={shown ? EyeOff : Eye}
              size="sm"
              onClick={() => setShown(!shown)}
            />
          )}
        </span>
        {!bare && <span className={styles.note}>{note}</span>}
      </div>
      <span className={styles.copy}>
        {line && (
          <IconButton
            label={t('Chép cả dòng')}
            icon={ClipboardCopy}
            size="sm"
            onClick={() => void copyText(`${line}: ${value}`)}
          />
        )}
        {value && (
          <IconButton
            label={t('Chép giá trị')}
            icon={Copy}
            size="sm"
            onClick={() => void copyText(value)}
          />
        )}
      </span>
    </div>
  );
}
