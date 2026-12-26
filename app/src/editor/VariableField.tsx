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
import { useRevealText } from './place';
import { replaceText } from './replaceText';
import { SelectionBar, useSelected } from './SelectionBar';
import { type Offer, SuggestionRow, Suggestions } from './Suggestions';
import { type Suggestion, suggestionsAt } from './suggest';
import { splitTemplate, typingName, variableState } from './template';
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
  /**
   * Các dòng do nơi gọi tự tìm, hiện khi không có gợi ý biến. Lúc đầu chưa dòng nào được chọn nên
   * Enter vẫn là `onEnter`; mũi tên xuống thì vào danh sách.
   */
  offers?: readonly Offer[] | undefined;
  placeholder?: string | undefined;
  /** Địa chỉ của ô trong phần tử đang sửa, để kết quả tìm mở tới đúng ô. */
  place?: string | undefined;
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
  onPasteText?: ((text: string, input: HTMLTextAreaElement) => boolean) | undefined;
  onKeyDown?: ((event: KeyboardEvent<HTMLTextAreaElement>) => void) | undefined;
  className?: string | undefined;
  ref?: Ref<HTMLTextAreaElement | null>;
}

const MOST_ROWS = 8;
const HOVER_DELAY = 350;
const NO_OFFERS: readonly Offer[] = [];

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
  offers = NO_OFFERS,
  placeholder,
  place,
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
  const field = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLTextAreaElement>(null);
  const layer = useRef<HTMLDivElement>(null);
  const mark = useRef<HTMLSpanElement>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const [caret, setCaret] = useState<number | null>(null);
  /** `null` khi người dùng chưa đi vào danh sách. */
  const [pointed, setPointed] = useState<number | null>(null);
  const [hovered, setHovered] = useState<Hovered | null>(null);
  const dynamic = useDynamicVariables();
  const list = useId();
  useImperativeHandle(ref, () => input.current as HTMLTextAreaElement, []);
  useRevealText(place, input);
  const { selected, look, hide } = useSelected(input, readOnly);

  const found = useMemo(
    () => (caret === null ? [] : suggestionsAt(value, caret, { variables, dynamic, suggestions })),
    [caret, value, variables, dynamic, suggestions],
  );
  const isOffering = caret !== null && !found.length && !typingName(value, caret);
  const rows: readonly Offer[] = isOffering
    ? offers
    : found.map((one) => ({
        key: one.label,
        content: <SuggestionRow {...one} />,
        run: () => fill(one),
      }));
  const open = rows.length > 0;
  const current = Math.min(pointed ?? (isOffering ? -1 : 0), rows.length - 1);
  const flaw = given === undefined && !multiline ? hiddenFlaw(value) : given;
  const close = () => setCaret(null);

  const fill = ({ from, to, text }: Suggestion) => {
    if (input.current) replaceText(input.current, from, to, text);
  };

  const pick = ({ run }: Offer) => {
    close();
    run();
  };

  const keyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.nativeEvent.isComposing) return;
    if (open && navigate(event)) return;
    if (selected && event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      hide();
      return;
    }
    if (event.key === 'Enter' && !(multiline && event.shiftKey)) {
      event.preventDefault();
      close();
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
    const chosen = rows[current];
    // Đi hết danh sách của nơi gọi thì về lại ô nhập, để Enter lại là `onEnter`.
    const first = isOffering ? -1 : 0;
    const places = rows.length - first;
    if (step) setPointed(((current - first + step + places) % places) + first);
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

  const lines = multiline ? Math.min(MOST_ROWS, value.split('\n').length) : 1;
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: chỉ để biết chuột rời đi, thẻ của biến cũng mở được bằng bàn phím trong bảng biến
    <div
      ref={field}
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
        rows={lines}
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
        aria-activedescendant={open && current >= 0 ? `${list}-${current}` : undefined}
        onChange={(event) => {
          const { value: next, selectionStart } = event.target;
          setPointed(null);
          setCaret(selectionStart);
          onChange(multiline ? next : next.replace(/[\r\n]+/g, ''));
        }}
        onPaste={(event) => {
          const text = event.clipboardData.getData('text/plain');
          if (onPasteText?.(text, event.currentTarget)) event.preventDefault();
        }}
        onScroll={({ currentTarget }) => {
          if (!layer.current) return;
          layer.current.scrollLeft = currentTarget.scrollLeft;
          layer.current.scrollTop = currentTarget.scrollTop;
        }}
        onKeyDown={keyDown}
        onSelect={look}
        onBlur={({ relatedTarget }) => {
          close();
          if (!field.current?.contains(relatedTarget)) hide();
        }}
        onMouseMove={hover}
      />
      {open && (
        <Suggestions
          id={list}
          list={rows}
          current={current}
          wide={isOffering}
          anchor={() => (isOffering ? field : mark).current?.getBoundingClientRect()}
          onPoint={isOffering ? undefined : setPointed}
          onPick={pick}
        />
      )}
      {selected && !open && (
        <SelectionBar
          selected={selected}
          anchor={() => field.current?.getBoundingClientRect()}
          onDone={hide}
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
