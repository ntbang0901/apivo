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

/** A cookie or token thousands of characters long must not push other rows off screen. */
const LONG = 400;

interface TableProps {
  title?: string | undefined;
  hint?: ReactNode;
  /** Only names and values, for a table not below an editable one. */
  bare?: boolean;
  /** Only names the region, without drawing a title. */
  hideTitle?: boolean;
  /** Row height and font like the editable table right above, the whole table faded. */
  aligned?: boolean;
  children: ReactNode;
}

const BareContext = createContext(false);

/** A read-only table: name, value and note. Columns line up with the editable table above. */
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
  /** Masks the value until the user presses show, in case the screen is shared. */
  secret?: boolean;
  note?: ReactNode;
  /** The name in words. When present the whole `name: value` line can be copied. */
  line?: string;
  dim?: boolean;
  /** Disabled: faded but not struck through. */
  faded?: boolean;
  /** The row number, for one context menu over the whole table. */
  index?: number;
  /** When present the row can be toggled. */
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
              label={shown ? t('Hide value') : t('Show value')}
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
            label={t('Copy row')}
            icon={ClipboardCopy}
            size="sm"
            onClick={() => void copyText(`${line}: ${value}`)}
          />
        )}
        {value && (
          <IconButton
            label={t('Copy value')}
            icon={Copy}
            size="sm"
            onClick={() => void copyText(value)}
          />
        )}
      </span>
    </div>
  );
}
