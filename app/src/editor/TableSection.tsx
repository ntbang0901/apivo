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
  /** The table's name: Params, Headers… Also the key that remembers whether it is in text or row form. */
  label: string;
  /** The title text when it differs from `label`. */
  title?: string | undefined;
  /** Draws no title, when the line above already says what this table is. */
  untitled?: boolean | undefined;
  rows: R[];
  onChange: (rows: R[]) => void;
  variables: VisibleVariable[];
  /** Without it the table can only be edited row by row. */
  format?: TextFormat<R> | undefined;
  /** Address of the table in the item being edited. */
  place?: string | undefined;
  /** What sits beside the table title. */
  tools?: ReactNode;
  /** The table in row form. */
  children: ReactNode;
}

/** The frame of one table: title and the button that switches between row editing and text editing. */
export function TableSection<R>(props: Props<R>) {
  const { label, title = label, untitled, format, place, tools, children } = props;
  const [bulk, setBulk] = useMemory(`bulk ${label}`, false, 'app');
  // The text form does not say which stretch belongs to which row, so switch to row form.
  useRevealWithin(place, () => setBulk(false));
  const button = useRef<HTMLButtonElement>(null);
  const pressed = useRef(false);
  // The two forms put the button in two places, so a button pressed by keyboard vanishes along with the
  // focus.
  // biome-ignore lint/correctness/useExhaustiveDependencies: only the moment of switching matters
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
      <span className={styles.bulkName}>{bulk ? t('Key-value edit') : t('Bulk edit')}</span>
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
            <span>{t('One key: value per line. Start a line with // to turn it off.')}</span>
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
  // Half-typed text like `a:` or `//` comes out different after being read into the table and written back.
  // While it still says what the table holds it has to stay, or the text changes under the cursor.
  const isCurrent = format.write(format.read(typed, rows)) === text;
  return (
    <CodeEditor
      label={t('{table} as text', { table: label })}
      value={isCurrent ? typed : text}
      onChange={(next) => {
        setTyped(next);
        onChange(format.read(next, rows));
      }}
      variables={variables}
      placeholder={t('Name: value\n// A row starting with two slashes is off')}
      fit
      className={styles.text}
    />
  );
}
