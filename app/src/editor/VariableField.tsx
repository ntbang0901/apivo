import clsx from 'clsx';
import {
  type KeyboardEvent,
  type ReactNode,
  type Ref,
  useContext,
  useId,
  useImperativeHandle,
  useMemo,
  useRef,
  useState,
} from 'react';
import type { VisibleVariable } from '@/engine/api';
import { useSettings } from '@/state/settings';
import { useDynamicVariables, useVariableFunctions } from './dynamic';
import { type Flaw, hiddenFlaw } from './flaws';
import { type FocusedText, fieldBefore, focusText } from './focused';
import { ItemContext, isLed, useRevealText } from './place';
import { replaceText } from './replaceText';
import { useSelectionBar } from './SelectionBar';
import { type Offer, SuggestionRow, Suggestions } from './Suggestions';
import { type Suggestion, suggestionsAt } from './suggest';
import { pieceAt, splitTemplate, typingName, variableState } from './template';
import { variableTools } from './tools';
import { useSelectionMenu } from './useSelectionMenu';
import { useVariableCard } from './useVariableCard';
import styles from './VariableField.module.css';
import { VariableStops } from './VariableStops';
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
  /** Những đoạn được tô riêng ngoài biến, bấm vào giữa đoạn thì `onSpot`. */
  spots?: readonly Spot[] | undefined;
  onSpot?: ((spot: Spot) => void) | undefined;
  /** Gạch ngang chữ: ô thuộc một dòng không được gửi đi. */
  struck?: boolean | undefined;
  /** Che như ô mật khẩu, trừ tên các `{{biến}}`. */
  masked?: boolean;
  /** Nhận con trỏ ngay khi hiện ra. Chỉ dùng khi người dùng vừa bấm một thứ để tới đây gõ. */
  autoFocus?: boolean;
  onEnter?: (() => void) | undefined;
  /** Trả về `true` khi nơi gọi đã tự xử lý chữ được dán. */
  onPasteText?: ((text: string, input: HTMLTextAreaElement) => boolean) | undefined;
  onKeyDown?: ((event: KeyboardEvent<HTMLTextAreaElement>) => void) | undefined;
  className?: string | undefined;
  ref?: Ref<HTMLTextAreaElement | null>;
}

export interface Spot {
  from: number;
  to: number;
  /** Đoạn đã có giá trị, đoạn còn thiếu, hoặc đoạn nên đổi thành thứ khác. */
  tone: 'known' | 'unknown' | 'suggest';
}

const MOST_ROWS = 8;
const NO_SPOTS: readonly Spot[] = [];
const NO_OFFERS: readonly Offer[] = [];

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
  struck = false,
  spots = NO_SPOTS,
  onSpot,
  masked = false,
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
  const [caret, setCaret] = useState<number | null>(null);
  const [focused, setFocused] = useState(false);
  /** `null` khi người dùng chưa đi vào danh sách. */
  const [pointed, setPointed] = useState<number | null>(null);
  const item = useContext(ItemContext);
  const { hover, leave, open: openCard, card } = useVariableCard(() => layer.current, variables);
  const dynamic = useDynamicVariables();
  const functions = useVariableFunctions();
  const list = useId();
  useImperativeHandle(ref, () => input.current as HTMLTextAreaElement, []);
  useRevealText(place, input);

  // Ô nhập có thể vẽ trước khi cài đặt đọc xong.
  const suggestsNames = useSettings((state) => state.editor?.variableSuggestions ?? true);
  const found = useMemo(
    () =>
      caret === null || (!suggestsNames && typingName(value, caret))
        ? []
        : suggestionsAt(value, caret, { variables, dynamic, functions, suggestions }),
    [caret, value, variables, dynamic, functions, suggestions, suggestsNames],
  );
  const isOffering = caret !== null && !found.length && !typingName(value, caret);
  const rows: readonly Offer[] = isOffering
    ? offers
    : found.map((one) => ({
        key: one.label,
        content: <SuggestionRow {...one} />,
        run: () => void fill(one),
      }));
  const open = rows.length > 0;
  // Ô đã là một lựa chọn trọn vẹn thì Enter và Tab giữ nó, không đổi sang gợi ý dài hơn.
  const isWhole =
    caret !== null &&
    !typingName(value, caret) &&
    suggestions?.some((one) => one.toLowerCase() === value.trim().toLowerCase());
  /** Con trỏ có thể đứng ngoài danh sách. */
  const isFree = isOffering || isWhole;
  const current = Math.min(pointed ?? (isFree ? -1 : 0), rows.length - 1);
  // Ô trong bảng giữ nguyên văn khối nhiều dòng vừa dán, nên dấu xuống dòng ở đó không phải lỗi.
  const asPasted = plain && value.includes('\n');
  const flaw = given === undefined && !multiline && !asPasted ? hiddenFlaw(value) : given;
  const close = () => setCaret(null);

  const fill = async ({ from, to, text, select, picker }: Suggestion) => {
    const chosen = picker ? await variableTools().pickResponse?.() : text;
    if (!input.current || !chosen) return;
    replaceText(input.current, from, to, chosen);
    if (select) input.current.setSelectionRange(from + select[0], from + select[1]);
  };

  const pick = ({ run }: Offer) => {
    close();
    run();
  };

  const keyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.nativeEvent.isComposing) return;
    if (open && navigate(event)) return;
    if (bar && event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      hide();
      return;
    }
    // Alt+Enter mở thẻ của biến; bấm lệch ra ngoài biến thì không được thành gửi request.
    if (event.key === 'Enter' && !event.altKey && !(multiline && event.shiftKey)) {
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
    const first = isFree ? -1 : 0;
    const places = rows.length - first;
    if (step) setPointed(((current - first + step + places) % places) + first);
    else if ((event.key === 'Enter' || event.key === 'Tab') && !event.altKey && chosen)
      pick(chosen);
    else if (event.key === 'Escape') close();
    else return false;
    event.preventDefault();
    event.stopPropagation();
    return true;
  };

  const read = (): FocusedText | null => {
    const element = input.current;
    if (!element) return null;
    const replace = (text: string) =>
      replaceText(element, element.selectionStart, element.selectionEnd, text);
    return {
      element,
      item,
      selected: () => element.value.slice(element.selectionStart, element.selectionEnd),
      replace: readOnly ? undefined : replace,
      use: readOnly
        ? undefined
        : (name) => {
            replace(`{{${name}}}`);
            return true;
          },
      hint: () =>
        fieldBefore(element.value.slice(0, element.selectionStart)) || nameBeside(element),
      variable: () => {
        const at = pieceAt(element.value, element.selectionStart)?.from;
        return layer.current?.querySelector<HTMLElement>(`[data-from="${at}"]`) ?? null;
      },
      openCard: (place) => openCard(place, true),
    };
  };
  const { openMenu, menu } = useSelectionMenu(read);
  const { look, hide, bar } = useSelectionBar(read, () => field.current?.getBoundingClientRect());

  const all = value.split('\n').length;
  /** Trong bảng, giá trị nhiều dòng chỉ bung ra khi đang sửa. */
  const folded = plain && all > 1 && !focused;
  // Chữ nguyên văn nhiều dòng nằm trong ô một dòng, như khối JSON vừa dán, cũng phải xem được.
  const lines = folded || (!multiline && !plain) ? 1 : Math.min(MOST_ROWS, all);
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: chỉ để biết chuột rời đi, thẻ của biến cũng mở được bằng phím tắt
    <div
      ref={field}
      className={clsx(
        styles.field,
        size === 'lg' && styles.lg,
        plain && styles.plain,
        dim && styles.dim,
        struck && styles.struck,
        className,
      )}
      onMouseLeave={leave}
    >
      <div ref={layer} className={styles.layer} aria-hidden>
        <Marked
          text={value}
          variables={variables}
          caret={caret}
          mark={mark}
          masked={masked}
          spots={spots}
        />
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
          onChange(multiline || value.includes('\n') ? next : next.replace(/[\r\n]+/g, ''));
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
        onFocus={() => {
          setFocused(true);
          const text = read();
          if (text) focusText(text);
        }}
        onSelect={({ currentTarget }) => {
          if (!isLed(currentTarget)) look();
        }}
        onBlur={({ relatedTarget, currentTarget }) => {
          setFocused(false);
          currentTarget.scrollTop = 0;
          close();
          if (!field.current?.contains(relatedTarget)) hide();
        }}
        onClick={({ currentTarget }) => {
          const { selectionStart: at, selectionEnd } = currentTarget;
          const spot = spots.find(({ from, to }) => from < at && at < to);
          if (spot && at === selectionEnd) onSpot?.(spot);
        }}
        onContextMenu={openMenu}
        onMouseMove={hover}
      />
      {folded && (
        <span className={styles.folded} aria-hidden>
          ↵ …
        </span>
      )}
      {!asPasted && (
        <VariableStops
          text={value}
          layer={layer}
          input={input}
          spots={spots}
          onVariable={(chip) => openCard(chip, true)}
          onSpot={onSpot}
        />
      )}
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
      {!open && bar}
      {card}
      {menu}
    </div>
  );
}

/** Ô giá trị trong bảng: tên của dòng là tên hợp lý nhất cho biến. */
function nameBeside(input: HTMLTextAreaElement): string {
  const first = input.closest('[role="row"], tr')?.querySelector('textarea');
  return first && first !== input ? first.value : '';
}

interface MarkedProps {
  text: string;
  variables: VisibleVariable[];
  caret: number | null;
  mark: Ref<HTMLSpanElement>;
  masked: boolean;
  spots: readonly Spot[];
}

const OPEN_NAME = /\{\{[^{}]*$/;

function Marked({ text, variables, caret, mark, masked, spots }: MarkedProps) {
  const anchor = caret === null ? null : <span ref={mark} key="caret" />;
  const hide = (part: string, from: number, isTyped = false) => {
    if (!masked || !part) return part;
    // Tên biến đang gõ ngay trước con trỏ thì phải đọc được. Lúc khác, hai ngoặc nhọn không đóng
    // cũng chỉ là vài ký tự của mật khẩu.
    const open = isTyped ? part.search(OPEN_NAME) : -1;
    const end = open < 0 ? part.length : open;
    return [
      <span key={`che ${from}`} className={styles.masked}>
        {part.slice(0, end)}
      </span>,
      part.slice(end),
    ];
  };
  const parts = splitTemplate(text).flatMap((piece) =>
    piece.name === undefined ? cutAt(piece.text, piece.from, spots) : [{ ...piece }],
  );
  const pieces = parts.flatMap((piece: Piece) => {
    const { text: part, from, name, spot, continued } = piece;
    if (name !== undefined) {
      const inside = caret !== null && caret > from && caret < from + part.length;
      return [
        <span
          key={from}
          data-variable={name}
          data-from={from}
          className={clsx(marks.variable, marks[variableState(name, variables)])}
        >
          {part}
        </span>,
        inside ? anchor : null,
      ];
    }
    // Con trỏ ở chỗ cắt thì đã thuộc đoạn đứng trước.
    const start = continued ? from + 1 : from;
    let shown: (ReactNode | null)[] = [hide(part, from)].flat();
    if (caret !== null && caret >= start && caret <= from + part.length) {
      const before = part.slice(0, caret - from);
      shown = [hide(before, from, true), anchor, hide(part.slice(caret - from), caret)].flat();
    }
    if (!spot) return shown;
    return (
      <span key={`spot ${from}`} data-from={from} className={clsx(marks.variable, marks[spot])}>
        {shown}
      </span>
    );
  });
  return (
    <>
      {pieces}
      {/* Dòng cuối trống thì trình duyệt không tính chiều cao cho nó. */}
      {text.endsWith('\n') && ' '}
    </>
  );
}

interface Piece {
  text: string;
  from: number;
  name?: string;
  spot?: Spot['tone'];
  /** Cắt ra từ giữa một đoạn chữ. */
  continued?: boolean;
}

/** Cắt một đoạn chữ thường ở hai đầu của các chỗ tô riêng. */
function cutAt(text: string, from: number, spots: readonly Spot[]): Piece[] {
  const end = from + text.length;
  const inside = spots.filter((spot) => spot.from >= from && spot.to <= end);
  if (!inside.length) return [{ text, from }];
  const pieces: Piece[] = [];
  let at = from;
  const push = (to: number, spot?: Piece['spot']) => {
    if (to <= at) return;
    const piece = { text: text.slice(at - from, to - from), from: at, continued: at > from };
    pieces.push(spot ? { ...piece, spot } : piece);
    at = to;
  };
  for (const spot of inside) {
    push(spot.from);
    push(spot.to, spot.tone);
  }
  push(end);
  return pieces;
}
