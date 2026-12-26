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
  /** Trả về lý do giá trị chưa dùng được, lúc đó chữ vừa gõ ở lại trong ô. */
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
    // Chỉ bỏ đúng chữ vừa ghi, vì trong lúc chờ có thể đã gõ tiếp.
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
