import clsx from 'clsx';
import { ChevronRight } from 'lucide-react';
import { useState } from 'react';
import type { JsonValue } from '@/engine/api';
import { t } from '@/i18n';
import { LongText } from './LongText';
import styles from './ValueTree.module.css';

interface Props {
  value: JsonValue;
  /** Text at the top level shows bare, as in a console. */
  bare?: boolean;
  /** The top level starts open. */
  open?: boolean;
}

/** Entries shown at a time, so an array of millions does not freeze the interface. */
const STEP = 100;
/** Text longer than this many characters is folded. */
const LONG = 600;

/** A JSON value: compact on one line, click to open level by level. */
export function ValueTree({ value, bare = false, open = false }: Props) {
  if (value === null || typeof value !== 'object') return <Simple value={value} bare={bare} />;
  return <Branch value={value} initial={open} />;
}

function Simple({ value, bare }: { value: string | number | boolean | null; bare: boolean }) {
  if (typeof value === 'string') {
    const text = <LongText text={value} limit={LONG} />;
    return bare ? <span>{text}</span> : <span className={styles.string}>"{text}"</span>;
  }
  return (
    <span className={styles[typeof value === 'number' ? 'number' : 'word']}>{`${value}`}</span>
  );
}

type Container = JsonValue[] | { [key: string]: JsonValue };

function Branch({ value, initial }: { value: Container; initial: boolean }) {
  const [open, setOpen] = useState(initial);
  const [shown, setShown] = useState(STEP);
  const entries = Object.entries(value);
  if (!entries.length) return <span>{Array.isArray(value) ? '[]' : '{}'}</span>;
  return (
    <span className={styles.branch}>
      <button
        type="button"
        aria-expanded={open}
        className={styles.toggle}
        onClick={(event) => {
          event.stopPropagation();
          setOpen(!open);
        }}
      >
        <ChevronRight size={12} aria-hidden className={clsx(open && styles.open)} />
        <span className={styles.preview}>{open ? sizeOf(value) : previewOf(value)}</span>
      </button>
      {open && (
        <span className={styles.children}>
          {entries.slice(0, shown).map(([key, child]) => (
            <span key={key} className={styles.child}>
              <span className={styles.key}>{key}</span>: <ValueTree value={child} />
            </span>
          ))}
          {entries.length > shown && (
            <button type="button" className={styles.more} onClick={() => setShown(shown + STEP)}>
              {t('Show {count} more', { count: Math.min(STEP, entries.length - shown) })}
            </button>
          )}
        </span>
      )}
    </span>
  );
}

const sizeOf = (value: Container) =>
  Array.isArray(value)
    ? t('{count} {count:item|items}', { count: value.length })
    : t('{count} {count:field|fields}', { count: Object.keys(value).length });

const PREVIEW = 100;

/** The first few entries, enough to recognize the value without opening. */
function previewOf(value: Container): string {
  let text = '';
  const isList = Array.isArray(value);
  for (const [key, child] of Object.entries(value)) {
    if (text.length > PREVIEW) {
      text += ', …';
      break;
    }
    text += `${text && ', '}${isList ? '' : `${key}: `}${shortOf(child)}`;
  }
  return isList ? `[${text}]` : `{${text}}`;
}

function shortOf(value: JsonValue): string {
  if (Array.isArray(value)) return value.length ? '[…]' : '[]';
  if (value && typeof value === 'object') return Object.keys(value).length ? '{…}' : '{}';
  const text = JSON.stringify(value);
  return text.length > 40 ? `${text.slice(0, 40)}…` : text;
}
