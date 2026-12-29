import clsx from 'clsx';
import { ChevronRight } from 'lucide-react';
import { useState } from 'react';
import { jsonPath, type Path } from '@/features/parts/jsonPath';
import { t } from '@/i18n';
import styles from './ResponsePicker.module.css';
import { type Json, LongNumber } from './sample';

interface Props {
  value: Json;
  path: Path;
  name?: string;
  chosen: string;
  onPick: (path: string) => void;
}

/** Items shown at a time, so a very long array does not freeze the interface. */
const STEP = 50;
const SHORT = 80;

/** A JSON tree where clicking anywhere picks that place's path. */
export function JsonPicker({ value, path, name, chosen, onPick }: Props) {
  const [open, setOpen] = useState(path.length < 2);
  const [shown, setShown] = useState(STEP);
  const isBranch = value !== null && typeof value === 'object' && !(value instanceof LongNumber);
  const entries = isBranch ? Object.entries(value) : [];
  const own = jsonPath(path);
  return (
    <li className={styles.node}>
      <div className={clsx(styles.line, chosen === own && styles.chosen)}>
        {entries.length > 0 ? (
          <button
            type="button"
            aria-label={
              open ? t('Collapse {path}', { path: own }) : t('Expand {path}', { path: own })
            }
            aria-expanded={open}
            className={styles.toggle}
            onClick={() => setOpen(!open)}
          >
            <ChevronRight size={12} aria-hidden className={clsx(open && styles.open)} />
          </button>
        ) : (
          <span className={styles.toggle} />
        )}
        <button
          type="button"
          className={styles.pick}
          aria-label={t('Choose {path}', { path: own })}
          aria-pressed={chosen === own}
          onClick={() => onPick(own)}
        >
          {name !== undefined && <span className={styles.key}>{name}</span>}
          <span className={styles.value}>{shortOf(value)}</span>
        </button>
      </div>
      {open && entries.length > 0 && (
        <ul className={styles.children}>
          {entries.slice(0, shown).map(([key, child]) => (
            <JsonPicker
              key={key}
              value={child}
              path={[...path, Array.isArray(value) ? Number(key) : key]}
              name={key}
              chosen={chosen}
              onPick={onPick}
            />
          ))}
          {entries.length > shown && (
            <li>
              <button type="button" className={styles.more} onClick={() => setShown(shown + STEP)}>
                {t('Show {count} more', { count: Math.min(STEP, entries.length - shown) })}
              </button>
            </li>
          )}
        </ul>
      )}
    </li>
  );
}

function shortOf(value: Json): string {
  if (value instanceof LongNumber) return value.text;
  if (Array.isArray(value)) return t('{count} {count:item|items}', { count: value.length });
  if (value && typeof value === 'object') {
    return t('{count} {count:field|fields}', { count: Object.keys(value).length });
  }
  const text = JSON.stringify(value);
  return text.length > SHORT ? `${text.slice(0, SHORT)}…` : text;
}
