import { useId, useLayoutEffect, useRef, useState } from 'react';
import { formatDate, t } from '@/i18n';
import { Badge } from '@/ui/Labels';
import styles from './CookieTable.module.css';
import { fromInputTime, toInputTime } from './domains';
import type { CellProps } from './TextCell';

interface Props extends CellProps {
  /** `null` is a session cookie. */
  expires: number | null;
  expired: boolean;
  onCommit: (expires: number | null) => Promise<string | null>;
}

export function ExpiresCell(props: Props) {
  const { field, label, expires, expired, problem, onCommit, onProblem } = props;
  const [text, setText] = useState<string | null>(null);
  const id = useId();
  const button = useRef<HTMLButtonElement>(null);
  /** The input is about to give way to a button, and the user is typing, so focus has to stay here. */
  const keepsFocus = useRef(false);
  useLayoutEffect(() => {
    if (text !== null || !keepsFocus.current) return;
    keepsFocus.current = false;
    button.current?.focus();
  }, [text]);
  const initial = expires === null ? '' : toInputTime(expires);
  const forget = () => {
    setText(null);
    if (problem) onProblem(null);
  };
  const commit = async (input: HTMLInputElement) => {
    // A half-typed date gives an empty string, the same as deliberately clearing it.
    if (input.validity.badInput) return onProblem(t('The date and time are incomplete'));
    if (text === null || text === initial) return forget();
    const found = await onCommit(fromInputTime(text));
    onProblem(found);
    if (!found) setText(null);
  };
  if (text === null) {
    return (
      <>
        <button
          ref={button}
          type="button"
          data-field={field}
          aria-label={label}
          aria-describedby={`${id}-now`}
          className={styles.expires}
          onClick={() => setText(initial)}
        >
          <span id={`${id}-now`}>
            {expires === null ? (
              <span
                className={styles.session}
                title={t(
                  'The server set no expiry. The app keeps this cookie until you delete it.',
                )}
              >
                {t('Session§expiry')}
              </span>
            ) : (
              formatDate(expires, {
                year: 'numeric',
                month: 'numeric',
                day: 'numeric',
                hour: '2-digit',
                minute: '2-digit',
              })
            )}
            {expired && (
              <span className={styles.expiredMark}>
                <Badge tone="warn">{t('Expired')}</Badge>
              </span>
            )}
          </span>
        </button>
        {problem && (
          <div role="alert" className={styles.problem}>
            {problem}
          </div>
        )}
      </>
    );
  }
  return (
    <>
      <input
        type="datetime-local"
        className={styles.input}
        // biome-ignore lint/a11y/noAutofocus: this field only appears when the user just clicked to edit
        autoFocus
        data-field={field}
        aria-label={label}
        aria-invalid={problem ? true : undefined}
        aria-describedby={id}
        value={text}
        onChange={(event) => setText(event.target.value)}
        onBlur={(event) => void commit(event.currentTarget)}
        onKeyDown={(event) => {
          if (event.nativeEvent.isComposing) return;
          keepsFocus.current = event.key === 'Enter' || event.key === 'Escape';
          if (event.key === 'Enter') void commit(event.currentTarget);
          if (event.key === 'Escape') forget();
        }}
      />
      <div id={id} className={problem ? styles.problem : styles.note}>
        {problem ?? t('Clear it for a session cookie')}
      </div>
    </>
  );
}
