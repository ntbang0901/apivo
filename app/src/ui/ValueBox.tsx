import clsx from 'clsx';
import type { ComponentProps } from 'react';
import styles from './ValueBox.module.css';

type Props = Omit<ComponentProps<'textarea'>, 'rows' | 'value'> & {
  value: string;
  /** Hiện dấu chấm thay chữ, như ô mật khẩu. */
  masked?: boolean;
  /** Enter không kèm phím nào. ⇧Enter và ⌥Enter vẫn xuống dòng. */
  onEnter?: () => void;
};

const MOST_ROWS = 6;

/**
 * Ô cho một giá trị có thể nhiều dòng, như khóa PEM, kể cả khi giá trị đó bị che. Ô nhập một dòng tự
 * bỏ mọi dấu xuống dòng, nên giá trị đi qua đó là hỏng.
 */
export function ValueBox({ masked, onEnter, onKeyDown, className, value, ...rest }: Props) {
  return (
    <textarea
      autoComplete="off"
      spellCheck={false}
      // Dòng dài thì cuộn ngang: tự xuống dòng là không đủ chỗ cho số dòng thật của giá trị.
      wrap="off"
      {...rest}
      value={value}
      rows={Math.min(MOST_ROWS, value.split('\n').length)}
      className={clsx(styles.box, className)}
      data-masked={masked || undefined}
      onKeyDown={(event) => {
        onKeyDown?.(event);
        // Mod+Enter là phím gửi của app, để nó đi tiếp.
        const isModified = event.shiftKey || event.altKey || event.metaKey || event.ctrlKey;
        const isPlain = event.key === 'Enter' && !isModified;
        if (!onEnter || !isPlain || event.defaultPrevented || event.nativeEvent.isComposing) return;
        event.preventDefault();
        onEnter();
      }}
    />
  );
}
