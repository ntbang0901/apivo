import type { ReactNode } from 'react';
import { t } from '@/i18n';
import { openSettings } from '@/state/settingsPage';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { Skeleton } from '@/ui/Skeleton';
import { SearchField } from '@/ui/TextField';
import type { Loaded } from './remote';
import styles from './server.module.css';

export function Heading({ title, children }: { title: string; children?: ReactNode }) {
  return (
    <div className={styles.heading}>
      <h2 tabIndex={-1} className={styles.title}>
        {title}
      </h2>
      {children && <div className={styles.actions}>{children}</div>}
    </div>
  );
}

/** What a part of the tab shows while it waits or when the server did not answer. */
export function Answer<T>({
  from,
  children,
}: {
  from: Loaded<T>;
  children: (data: T) => ReactNode;
}) {
  const { data, problem, reload } = from;
  return (
    <>
      {problem && (
        <Banner
          kind="error"
          actions={
            problem.kind === 'noKey' ? (
              <Button size="sm" onClick={() => openSettings('server')}>
                {t('Sign in again')}
              </Button>
            ) : (
              <Button size="sm" busy={from.loading} onClick={() => void reload()}>
                {t('Try again')}
              </Button>
            )
          }
        >
          {problem.message}
        </Banner>
      )}
      {data === undefined ? !problem && <Skeleton /> : children(data)}
    </>
  );
}

/** The field that narrows a list down by name. Escape empties it. */
export function Find({
  label,
  value,
  onChange,
}: {
  label: string;
  value: string;
  onChange: (next: string) => void;
}) {
  return (
    <SearchField
      className={styles.search}
      label={label}
      value={value}
      onChange={onChange}
      onKeyDown={(event) => {
        if (event.key !== 'Escape' || !value || event.nativeEvent.isComposing) return;
        event.preventDefault();
        onChange('');
      }}
    />
  );
}

/** A day, as `YYYY-MM-DD`. The platform draws the calendar. */
export function DateField({
  label,
  hideLabel,
  onChange,
  ...rest
}: {
  label: string;
  hideLabel?: boolean;
  value: string;
  min?: string | undefined;
  max?: string | undefined;
  onChange: (day: string) => void;
}) {
  return (
    <label className={styles.day}>
      <span className={hideLabel ? 'sr-only' : styles.dim}>{label}</span>
      <input
        type="date"
        className={styles.date}
        onChange={(event) => onChange(event.target.value)}
        {...rest}
      />
    </label>
  );
}

/** Nothing to list. When a filter is why, the way out is right there. */
export function Nothing({ children, clear }: { children: string; clear?: (() => void) | false }) {
  return (
    <div className={styles.actions}>
      <span className={styles.dim}>{children}</span>
      {clear && (
        <Button size="sm" variant="ghost" onClick={clear}>
          {t('Clear filters')}
        </Button>
      )}
    </div>
  );
}

export function Card({ name, value, note }: { name: string; value: string; note?: string }) {
  return (
    <div className={styles.card}>
      <span className={styles.dim}>{name}</span>
      <strong>{value}</strong>
      {note && <span className={styles.dim}>{note}</span>}
    </div>
  );
}

export function Badge({ kind, children }: { kind?: 'ok' | 'warn' | 'dim'; children: ReactNode }) {
  return (
    <span className={styles.badge} data-kind={kind}>
      {children}
    </span>
  );
}
