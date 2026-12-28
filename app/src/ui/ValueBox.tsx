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
  /** Shows dots instead of the text, like a password field. */
  masked?: boolean;
  /** Enter with no other key. ⇧Enter and ⌥Enter still add a line. */
  onEnter?: () => void;
  onFocus?: (event: FocusEvent<Field>) => void;
  onBlur?: () => void;
  'data-first-focus'?: boolean | undefined;
}

const MOST_ROWS = 6;

/**
 * A box for a value that may have several lines, such as a PEM key, even while it is masked. A one
 * line input drops every line break, so a value passing through it is broken.
 *
 * Masked with a single line it uses a real password field: the system blocks key reading, screen
 * readers do not speak the text, and it cannot be copied out.
 */
export function ValueBox(props: Props) {
  const { value, onValue, masked, onEnter, onFocus, onBlur, className, wrap, ...others } = props;
  // A replaced box would take focus again, pulling the keyboard off the button that showed the value.
  const isOpened = useRef(false);
  useLayoutEffect(() => {
    isOpened.current = true;
  }, []);
  const rest = { ...others, autoFocus: others.autoFocus && !isOpened.current };
  // Once multiline, stay tall until empty, so the box does not swap while the user is deleting.
  const isTall = useRef(false);
  isTall.current = value !== '' && (isTall.current || value.includes('\n'));
  const isLine = masked && !isTall.current;
  const box = useRef<Field>(null);
  const isFocused = useRef(false);
  const caret = useRef<number | null>(null);

  // Changing the kind of box replaces the element, and React reports no blur when removing the old
  // one. A new box with `autoFocus` has focus and may have selected all, so still place the cursor.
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
    // A token copied from a file often brings a trailing newline, which a one line input drops itself.
    if (!text.replace(/\n+$/, '').includes('\n')) return;
    event.preventDefault();
    const { selectionStart, selectionEnd } = event.currentTarget;
    const start = selectionStart ?? value.length;
    caret.current = start + text.length;
    onValue(value.slice(0, start) + text + value.slice(selectionEnd ?? start));
  };

  // A one line input ignores ⇧Enter, so the line is added here and the box turns into a tall one.
  const addLine = ({ currentTarget }: KeyboardEvent<Field>) => {
    const { selectionStart, selectionEnd } = currentTarget;
    const start = selectionStart ?? value.length;
    caret.current = start + 1;
    onValue(`${value.slice(0, start)}\n${value.slice(selectionEnd ?? start)}`);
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
    onKeyDown: (event: KeyboardEvent<Field>) => {
      if (event.key !== 'Enter' || event.nativeEvent.isComposing) return;
      // Mod+Enter is the app's send key, so let it through.
      if (event.metaKey || event.ctrlKey) return;
      if (event.shiftKey || event.altKey) {
        if (!isLine) return;
        event.preventDefault();
        return addLine(event);
      }
      if (!onEnter) return;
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
      // Long lines scroll sideways: wrapping them would leave no room for the real lines of the value.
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
