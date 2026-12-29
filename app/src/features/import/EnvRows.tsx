import { useVirtualizer } from '@tanstack/react-virtual';
import { Eye, EyeOff } from 'lucide-react';
import { useLayoutEffect, useRef, useState } from 'react';
import { Cell, TableRow } from '@/editor/Table';
import type { EnvValue } from '@/engine/api';
import { t } from '@/i18n';
import { IconButton } from '@/ui/Button';
import { Checkbox } from '@/ui/Toggle';
import styles from './DotenvFields.module.css';

/** One table row with the line above it. */
const ROW = 29;

interface Props {
  variables: EnvValue[];
  onChange: (variables: EnvValue[]) => void;
}

/**
 * The variable table rows. A `.env` file can have thousands of lines, so only rows near the view are drawn in
 * the scroll pane holding the table.
 */
export function EnvRows({ variables, onChange }: Props) {
  const top = useRef<HTMLDivElement>(null);
  // The row showing its value. Kept here so scrolling away does not forget it, and removing a row shifts it.
  const [shownAt, setShownAt] = useState<number[]>([]);
  const remove = (index: number) => {
    setShownAt(shownAt.filter((at) => at !== index).map((at) => (at > index ? at - 1 : at)));
    onChange(variables.toSpliced(index, 1));
  };
  const reveal = (index: number) =>
    setShownAt(
      shownAt.includes(index) ? shownAt.filter((at) => at !== index) : [...shownAt, index],
    );
  const [place, setPlace] = useState<{ scroll: Element; margin: number } | null>(null);
  // Measured again on every render: what is above the table, such as the notes list, can grow.
  useLayoutEffect(() => {
    const scroll = top.current?.closest('[data-scroll]');
    if (!top.current || !scroll) return;
    const inside = top.current.getBoundingClientRect().top - scroll.getBoundingClientRect().top;
    const margin = Math.round(inside + scroll.scrollTop);
    if (place?.scroll !== scroll || place.margin !== margin) setPlace({ scroll, margin });
  });
  const rows = useVirtualizer({
    count: variables.length,
    getScrollElement: () => place?.scroll ?? null,
    estimateSize: () => ROW,
    scrollMargin: place?.margin ?? 0,
    // Before the scroll pane is known, the first few rows are drawn anyway.
    initialRect: { width: 0, height: 600 },
    overscan: 20,
  });
  const change = (index: number, some: Partial<EnvValue>) =>
    onChange(variables.map((row, at) => (at === index ? { ...row, ...some } : row)));
  const shown = rows.getVirtualItems();
  const before = shown[0] ? shown[0].start - rows.options.scrollMargin : 0;
  const end = shown.at(-1)?.end ?? rows.options.scrollMargin;
  const after = rows.getTotalSize() - (end - rows.options.scrollMargin);
  return (
    <>
      <div ref={top} className={styles.gap} style={{ height: before }} />
      {shown.map(({ index }) => {
        const row = variables[index];
        return (
          row && (
            <TableRow key={index} index={index} name={row.name} onRemove={() => remove(index)}>
              <Cell>
                <input
                  className={styles.input}
                  aria-label={t('Name, row {row}', { row: index + 1 })}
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
                  shown={shownAt.includes(index)}
                  onReveal={() => reveal(index)}
                  onChange={(value) => change(index, { value })}
                />
              </Cell>
              <Cell className={styles.secret}>
                <Checkbox
                  label={t('Keep {name} secret', { name: row.name })}
                  hideLabel
                  checked={row.secret}
                  onChange={(secret) => change(index, { secret })}
                />
              </Cell>
            </TableRow>
          )
        );
      })}
      <div className={styles.gap} style={{ height: after }} />
    </>
  );
}

interface ValueProps {
  row: EnvValue;
  index: number;
  shown: boolean;
  onReveal: () => void;
  onChange: (value: string) => void;
}

function ValueInput({ row, index, shown, onReveal, onChange }: ValueProps) {
  return (
    <div className={styles.value}>
      <input
        className={styles.input}
        aria-label={t('Value, row {row}', { row: index + 1 })}
        type={row.secret && !shown ? 'password' : 'text'}
        value={row.value}
        spellCheck={false}
        autoComplete="off"
        onChange={(event) => onChange(event.target.value)}
      />
      {row.secret && (
        <IconButton
          label={shown ? t('Hide value') : t('Show value')}
          icon={shown ? EyeOff : Eye}
          size="sm"
          onClick={onReveal}
        />
      )}
    </div>
  );
}
