import clsx from 'clsx';
import {
  type ClipboardEvent,
  type ComponentProps,
  type FocusEvent,
  type KeyboardEvent,
  useLayoutEffect,
  useRef,
} from 'react';
import styles from './ValueBox.module.css';

type Field = HTMLInputElement & HTMLTextAreaElement;

interface Props
  extends Pick<
    ComponentProps<'textarea'>,
    'autoFocus' | 'className' | 'disabled' | 'placeholder' | 'wrap' | 'aria-label'
  > {
  value: string;
  onValue: (value: string) => void;
  /** Hiện dấu chấm thay chữ, như ô mật khẩu. */
  masked?: boolean;
  /** Enter không kèm phím nào. ⇧Enter và ⌥Enter vẫn xuống dòng. */
  onEnter?: () => void;
  onFocus?: (event: FocusEvent<Field>) => void;
  onBlur?: () => void;
  'data-first-focus'?: boolean | undefined;
}

const MOST_ROWS = 6;

/**
 * Ô cho một giá trị có thể nhiều dòng, như khóa PEM, kể cả khi giá trị đó bị che. Ô nhập một dòng tự
 * bỏ mọi dấu xuống dòng, nên giá trị đi qua đó là hỏng.
 *
 * Bị che mà chỉ một dòng thì dùng ô mật khẩu thật: hệ điều hành chặn đọc phím, trình đọc màn hình
 * không đọc chữ, và không chép ra được.
 */
export function ValueBox(props: Props) {
  const { value, onValue, masked, onEnter, onFocus, onBlur, className, wrap, ...rest } = props;
  // Đã nhiều dòng thì giữ ô cao tới khi trống, để không đổi ô dưới tay người đang xóa bớt.
  const isTall = useRef(false);
  isTall.current = value !== '' && (isTall.current || value.includes('\n'));
  const isLine = masked && !isTall.current;
  const box = useRef<Field>(null);
  const isFocused = useRef(false);
  const caret = useRef<number | null>(null);

  // Đổi loại ô là thay phần tử, và React không báo mất focus lúc gỡ phần tử cũ. Ô mới có `autoFocus`
  // thì đã tự nhận focus và có thể đã chọn hết chữ, nên con trỏ vẫn phải đặt lại.
  const wasLine = useRef(isLine);
  useLayoutEffect(() => {
    if (wasLine.current === isLine) return;
    wasLine.current = isLine;
    if (!isFocused.current) return;
    box.current?.focus();
    const at = caret.current ?? box.current?.value.length ?? 0;
    box.current?.setSelectionRange(at, at);
    caret.current = null;
  }, [isLine]);

  const paste = (event: ClipboardEvent<Field>) => {
    const text = event.clipboardData.getData('text/plain').replace(/\r\n?/g, '\n');
    // Token chép từ một file hay kéo theo dấu xuống dòng cuối, ô một dòng tự bỏ nó đi.
    if (!text.replace(/\n+$/, '').includes('\n')) return;
    event.preventDefault();
    const { selectionStart, selectionEnd } = event.currentTarget;
    const start = selectionStart ?? value.length;
    caret.current = start + text.length;
    onValue(value.slice(0, start) + text + value.slice(selectionEnd ?? start));
  };

  const shared = {
    ...rest,
    ref: box,
    value,
    autoComplete: 'off',
    spellCheck: false,
    onChange: ({ target }: { target: { value: string } }) => onValue(target.value),
    onFocus: (event: FocusEvent<Field>) => {
      isFocused.current = true;
      onFocus?.(event);
    },
    onBlur: () => {
      isFocused.current = false;
      onBlur?.();
    },
    onKeyDown: (event: KeyboardEvent) => {
      // Mod+Enter là phím gửi của app, để nó đi tiếp.
      const isModified = event.shiftKey || event.altKey || event.metaKey || event.ctrlKey;
      const isPlain = event.key === 'Enter' && !isModified;
      if (!onEnter || !isPlain || event.nativeEvent.isComposing) return;
      event.preventDefault();
      onEnter();
    },
  };

  if (isLine) {
    return <input type="password" className={className} onPaste={paste} {...shared} />;
  }
  const keepHidden = masked ? (event: ClipboardEvent) => event.preventDefault() : undefined;
  return (
    <textarea
      // Dòng dài thì cuộn ngang: tự xuống dòng là không đủ chỗ cho số dòng thật của giá trị.
      wrap={wrap ?? 'off'}
      rows={Math.min(MOST_ROWS, value.split('\n').length)}
      className={clsx(styles.box, className)}
      data-masked={masked || undefined}
      onCopy={keepHidden}
      onCut={keepHidden}
      {...shared}
    />
  );
}
