import { useVirtualizer } from '@tanstack/react-virtual';
import clsx from 'clsx';
import { CircleAlert, TriangleAlert } from 'lucide-react';
import { type KeyboardEvent, useRef } from 'react';
import type { ImportFile } from '@/engine/api';
import { t } from '@/i18n';
import { Checkbox } from '@/ui/Toggle';
import { describeCounts } from './choices';
import styles from './FileList.module.css';
import { choose, chooseAll, useImport } from './state';

const ROW = 44;

interface Props {
  files: ImportFile[];
  ignored: string[];
  ignoredCount: number;
}

export function FileList({ files, ignored, ignoredCount }: Props) {
  const { choices, current } = useImport();
  const box = useRef<HTMLDivElement>(null);
  const list = useVirtualizer({
    count: files.length,
    getScrollElement: () => box.current,
    estimateSize: () => ROW,
    overscan: 8,
    getItemKey: (index) => files[index]?.id ?? index,
  });
  const usable = files.filter(({ error }) => !error);
  const chosen = usable.filter(({ id }) => choices[id]?.on);
  const press = (event: KeyboardEvent) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    const at = files.findIndex(({ id }) => id === current);
    const file = files[at];
    if (step) {
      const next = files[at + step];
      event.preventDefault();
      if (!next) return;
      useImport.setState({ current: next.id });
      list.scrollToIndex(at + step);
    } else if (event.key === 'Enter') {
      // After choosing files by key you can import at once, without tabbing to the button.
      event.preventDefault();
      event.currentTarget.closest('form')?.requestSubmit();
    } else if (event.key === ' ' && event.target === event.currentTarget && file && !file.error) {
      event.preventDefault();
      choose(file.id, { on: !choices[file.id]?.on });
    }
  };
  return (
    <div className={styles.side}>
      <div className={styles.head}>
        <Checkbox
          label={t('Import {chosen} of {count} {count:file|files}', {
            chosen: chosen.length,
            count: files.length,
          })}
          checked={chosen.length > 0 && chosen.length === usable.length}
          indeterminate={chosen.length > 0 && chosen.length < usable.length}
          disabled={!usable.length}
          onChange={(on) => chooseAll((file, choice) => ({ ...choice, on: on && !file.error }))}
        />
      </div>
      <div
        ref={box}
        role="listbox"
        tabIndex={0}
        aria-label={t('Files to import')}
        aria-activedescendant={`import-${files.findIndex(({ id }) => id === current)}`}
        className={styles.list}
        onKeyDown={press}
      >
        <div className={styles.space} style={{ height: list.getTotalSize() }}>
          {list.getVirtualItems().map(({ index, key, start }) => {
            const file = files[index];
            return (
              file && (
                <FileRow
                  key={key}
                  id={`import-${index}`}
                  file={file}
                  top={start}
                  on={choices[file.id]?.on ?? false}
                  isCurrent={file.id === current}
                />
              )
            );
          })}
        </div>
      </div>
      {ignoredCount > 0 && (
        <details className={styles.ignored}>
          <summary>
            {t('Skipped {count} unrecognized {count:file|files}', { count: ignoredCount })}
          </summary>
          <ul className="selectable">
            {ignored.map((name, index) => (
              <li key={index}>{name}</li>
            ))}
            {ignoredCount > ignored.length && (
              <li>
                {t('and {count} more {count:file|files}', { count: ignoredCount - ignored.length })}
              </li>
            )}
          </ul>
        </details>
      )}
    </div>
  );
}

interface RowProps {
  id: string;
  file: ImportFile;
  top: number;
  on: boolean;
  isCurrent: boolean;
}

function FileRow({ id, file, top, on, isCurrent }: RowProps) {
  const name = file.name || t('Pasted text');
  const { error } = file;
  const noted = file.notes.length + file.unlisted;
  const start = name.lastIndexOf('/') + 1;
  const about = error
    ? t('Cannot be read')
    : [file.formatName, describeCounts(file.counts)].filter(Boolean).join(' · ');
  return (
    // biome-ignore lint/a11y/useKeyWithClickEvents: keys are listened for on the whole list
    <div
      id={id}
      role="option"
      tabIndex={-1}
      aria-selected={isCurrent}
      className={clsx(styles.row, isCurrent && styles.current)}
      style={{ top }}
      onClick={() => useImport.setState({ current: file.id })}
    >
      <Checkbox
        label={t('Import {name}', { name })}
        hideLabel
        skipTab
        checked={on}
        disabled={error !== null}
        onChange={(next) => choose(file.id, { on: next })}
      />
      <div className={styles.words}>
        <div className={styles.name} title={name}>
          {start > 0 && <span className={styles.folder}>{name.slice(0, start)}</span>}
          <span className={styles.file}>{name.slice(start)}</span>
        </div>
        <div className={clsx(styles.about, error && styles.broken)} title={about}>
          {about}
        </div>
      </div>
      {error ? (
        <CircleAlert size={14} aria-hidden className={styles.broken} />
      ) : (
        noted > 0 && (
          <span
            className={styles.noted}
            title={t('{count} {count:item|items} to review', { count: noted })}
          >
            <TriangleAlert size={13} aria-hidden />
            {noted}
          </span>
        )
      )}
    </div>
  );
}
