import { useId, useState } from 'react';
import styles from './CookieTable.module.css';

export interface CellProps {
  field: string;
  label: string;
  problem: string | null;
  onProblem: (problem: string | null) => void;
}

interface Props extends CellProps {
  value: string;
  /** Returns why the value cannot be used yet; the typed text then stays in the field. */
  onCommit: (text: string) => Promise<string | null>;
}

export function TextCell({ field, label, value, problem, onCommit, onProblem }: Props) {
  const [text, setText] = useState<string | null>(null);
  const id = useId();
  const forget = () => {
    setText(null);
    if (problem) onProblem(null);
  };
  const commit = async () => {
    if (text === null || text === value) return forget();
    const found = await onCommit(text);
    onProblem(found);
    // Only clears the exact text just saved, since more may have been typed while waiting.
    if (!found) setText((now) => (now === text ? null : now));
  };
  return (
    <>
      <input
        className={styles.input}
        data-field={field}
        data-typing={text === null ? undefined : true}
        aria-label={label}
        aria-invalid={problem ? true : undefined}
        aria-describedby={problem ? id : undefined}
        title={value}
        value={text ?? value}
        autoComplete="off"
        autoCorrect="off"
        spellCheck={false}
        onChange={(event) => setText(event.target.value)}
        onBlur={() => void commit()}
        onKeyDown={(event) => {
          if (event.nativeEvent.isComposing) return;
          if (event.key === 'Enter') void commit();
          if (event.key === 'Escape') forget();
        }}
      />
      {problem && (
        <div id={id} role="alert" className={styles.problem}>
          {problem}
        </div>
      )}
    </>
  );
}
