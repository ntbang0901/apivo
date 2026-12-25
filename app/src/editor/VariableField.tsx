import clsx from 'clsx';
import {
  type KeyboardEvent,
  type MouseEvent,
  type Ref,
  useId,
  useImperativeHandle,
  useMemo,
  useRef,
  useState,
} from 'react';
import type { VisibleVariable } from '@/engine/api';
import { useDynamicVariables } from './dynamic';
import { type Flaw, hiddenFlaw } from './flaws';
import { Suggestions } from './Suggestions';
import { type Suggestion, suggestionsAt } from './suggest';
import { splitTemplate, variableState } from './template';
import { VariableCard } from './VariableCard';
import styles from './VariableField.module.css';
import marks from './variables.module.css';

interface Props {
  /** Tên của ô, cho trình đọc màn hình. */
  label: string;
  value: string;
  onChange: (value: string) => void;
  variables: VisibleVariable[];
  /** Gợi ý cho cả ô, ví dụ tên các header quen thuộc. */
  suggestions?: readonly string[] | undefined;
  placeholder?: string | undefined;
  /** Cho xuống dòng bằng Shift+Enter, và ô cao dần theo số dòng. */
  multiline?: boolean;
  size?: 'md' | 'lg';
  /** Không viền, dùng trong bảng và trong thanh địa chỉ. */
  plain?: boolean;
  /** Chỗ hỏng cần khoanh lại. Thiếu thì chỉ tìm những ký tự mắt không thấy được. */
  flaw?: Flaw | null | undefined;
  readOnly?: boolean;
  dim?: boolean;
  /** Nhận con trỏ ngay khi hiện ra. Chỉ dùng khi người dùng vừa bấm một thứ để tới đây gõ. */
  autoFocus?: boolean;
  onEnter?: (() => void) | undefined;
  /** Trả về `true` khi nơi gọi đã tự xử lý chữ được dán. */
  onPasteText?: ((text: string) => boolean) | undefined;
  onKeyDown?: ((event: KeyboardEvent<HTMLTextAreaElement>) => void) | undefined;
  className?: string | undefined;
  ref?: Ref<HTMLTextAreaElement | null>;
}

const MOST_ROWS = 8;
const HOVER_DELAY = 350;

interface Hovered {
  name: string;
  place: HTMLElement;
}

/**
 * Ô nhập một dòng có tô màu và gợi ý `{{biến}}`.
 *
 * Chữ người dùng gõ nằm trong `<textarea>` thật để bộ gõ tiếng Việt, hoàn tác và trình đọc màn
 * hình chạy như mọi ô nhập khác. Phần tô màu là một lớp chữ giống hệt nằm bên dưới.
 */
export function VariableField({
  label,
  value,
  onChange,
  variables,
  suggestions,
  placeholder,
  multiline = false,
  size = 'md',
  plain = false,
  flaw: given,
  readOnly = false,
  dim = false,
  autoFocus = false,
  onEnter,
  onPasteText,
  onKeyDown,
  className,
  ref,
}: Props) {
  const input = useRef<HTMLTextAreaElement>(null);
  const layer = useRef<HTMLDivElement>(null);
  const mark = useRef<HTMLSpanElement>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const [caret, setCaret] = useState<number | null>(null);
  const [current, setCurrent] = useState(0);
  const [hovered, setHovered] = useState<Hovered | null>(null);
  const dynamic = useDynamicVariables();
  const list = useId();
  useImperativeHandle(ref, () => input.current as HTMLTextAreaElement, []);

  const found = useMemo(
    () => (caret === null ? [] : suggestionsAt(value, caret, { variables, dynamic, suggestions })),
    [caret, value, variables, dynamic, suggestions],
  );
  const open = found.length > 0;
  const flaw = given === undefined && !multiline ? hiddenFlaw(value) : given;
  const close = () => setCaret(null);

  const pick = ({ from, to, text }: Suggestion) => {
    close();
    if (input.current) replaceText(input.current, from, to, text);
  };

  const keyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.nativeEvent.isComposing) return;
    if (open && navigate(event)) return;
    if (event.key === 'Enter' && !(multiline && event.shiftKey)) {
      event.preventDefault();
      onEnter?.();
      return;
    }
    if (event.key === 'ArrowDown' && event.altKey && !open) {
      event.preventDefault();
      setCaret(event.currentTarget.selectionStart);
      return;
    }
    onKeyDown?.(event);
  };

  /** Phím dành cho danh sách gợi ý đang mở. */
  const navigate = (event: KeyboardEvent): boolean => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    const chosen = found[Math.min(current, found.length - 1)];
    if (step) setCurrent((found.length + current + step) % found.length);
    else if ((event.key === 'Enter' || event.key === 'Tab') && chosen) pick(chosen);
    else if (event.key === 'Escape') close();
    else return false;
    event.preventDefault();
    event.stopPropagation();
    return true;
  };

  /** Lớp chữ màu nằm dưới ô nhập nên phải tự dò xem chuột đang ở trên biến nào. */
  const hover = ({ clientX, clientY, buttons }: MouseEvent) => {
    clearTimeout(timer.current);
    if (buttons) return;
    timer.current = setTimeout(() => {
      const place = document
        .elementsFromPoint?.(clientX, clientY)
        .find((one): one is HTMLElement => one instanceof HTMLElement && 'variable' in one.dataset);
      if (place && layer.current?.contains(place)) {
        setHovered({ name: place.dataset.variable ?? '', place });
      }
    }, HOVER_DELAY);
  };

  const rows = multiline ? Math.min(MOST_ROWS, value.split('\n').length) : 1;
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: chỉ để biết chuột rời đi, thẻ của biến cũng mở được bằng bàn phím trong bảng biến
    <div
      className={clsx(
        styles.field,
        size === 'lg' && styles.lg,
        plain && styles.plain,
        dim && styles.dim,
        className,
      )}
      onMouseLeave={() => clearTimeout(timer.current)}
    >
      <div ref={layer} className={styles.layer} aria-hidden>
        <Marked text={value} variables={variables} caret={caret} mark={mark} />
        {flaw && (
          <div className={styles.flaw}>
            {value.slice(0, flaw.from)}
            <span>{value.slice(flaw.from, flaw.to)}</span>
          </div>
        )}
      </div>
      <textarea
        ref={input}
        className={styles.input}
        rows={rows}
        aria-label={label}
        aria-invalid={flaw ? true : undefined}
        title={flaw?.text}
        value={value}
        placeholder={placeholder}
        readOnly={readOnly}
        // biome-ignore lint/a11y/noAutofocus: nơi gọi chỉ bật khi người dùng vừa mở ô này để gõ
        autoFocus={autoFocus}
        autoComplete="off"
        autoCorrect="off"
        autoCapitalize="off"
        spellCheck={false}
        role="combobox"
        aria-autocomplete="list"
        aria-expanded={open}
        aria-controls={open ? list : undefined}
        aria-activedescendant={open ? `${list}-${Math.min(current, found.length - 1)}` : undefined}
        onChange={(event) => {
          const { value: next, selectionStart } = event.target;
          setCurrent(0);
          setCaret(selectionStart);
          onChange(multiline ? next : next.replace(/[\r\n]+/g, ''));
        }}
        onPaste={(event) => {
          if (onPasteText?.(event.clipboardData.getData('text/plain'))) event.preventDefault();
        }}
        onScroll={({ currentTarget }) => {
          if (!layer.current) return;
          layer.current.scrollLeft = currentTarget.scrollLeft;
          layer.current.scrollTop = currentTarget.scrollTop;
        }}
        onKeyDown={keyDown}
        onBlur={close}
        onMouseMove={hover}
      />
      {open && (
        <Suggestions
          id={list}
          list={found}
          current={Math.min(current, found.length - 1)}
          anchor={() => mark.current?.getBoundingClientRect()}
          onPoint={setCurrent}
          onPick={pick}
        />
      )}
      {hovered && (
        <VariableCard
          name={hovered.name}
          place={hovered.place}
          variables={variables}
          onClose={() => setHovered(null)}
        />
      )}
    </div>
  );
}

interface MarkedProps {
  text: string;
  variables: VisibleVariable[];
  caret: number | null;
  mark: Ref<HTMLSpanElement>;
}

function Marked({ text, variables, caret, mark }: MarkedProps) {
  const anchor = caret === null ? null : <span ref={mark} key="caret" />;
  const pieces = splitTemplate(text).flatMap(({ text: part, from, name }) => {
    if (name !== undefined) {
      const inside = caret !== null && caret > from && caret < from + part.length;
      return [
        <span
          key={from}
          data-variable={name}
          className={clsx(marks.variable, marks[variableState(name, variables)])}
        >
          {part}
        </span>,
        inside ? anchor : null,
      ];
    }
    if (caret === null || caret < from || caret > from + part.length) return part;
    return [part.slice(0, caret - from), anchor, part.slice(caret - from)];
  });
  return (
    <>
      {pieces}
      {/* Dòng cuối trống thì trình duyệt không tính chiều cao cho nó. */}
      {text.endsWith('\n') && ' '}
    </>
  );
}

/** Thay chữ như thể người dùng gõ, để vẫn hoàn tác được bằng ⌘Z. */
function replaceText(input: HTMLTextAreaElement, from: number, to: number, text: string): void {
  input.focus();
  input.setSelectionRange(from, to);
  if (document.execCommand?.('insertText', false, text)) return;
  input.setRangeText(text, from, to, 'end');
  input.dispatchEvent(new Event('input', { bubbles: true }));
}
