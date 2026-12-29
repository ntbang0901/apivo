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
  /** The field's name, for screen readers. */
  label: string;
  value: string;
  onChange: (value: string) => void;
  variables: VisibleVariable[];
  /** Suggestions for the whole field, for example common header names. */
  suggestions?: readonly string[] | undefined;
  /**
   * Rows the caller finds itself, shown when there is no variable suggestion. None is selected at first, so
   * Enter is still `onEnter`; arrow down goes into the list.
   */
  offers?: readonly Offer[] | undefined;
  placeholder?: string | undefined;
  /** Address of the field in the item being edited, so a search result opens the right field. */
  place?: string | undefined;
  /** Allows line breaks with Shift+Enter, and the field grows with its lines. */
  multiline?: boolean;
  size?: 'md' | 'lg';
  /** No border, used in tables and in the URL bar. */
  plain?: boolean;
  /** Flaws to underline. Without it only characters the eye cannot see are looked for. */
  flaw?: Flaw | null | undefined;
  readOnly?: boolean;
  dim?: boolean;
  /** Stretches colored on their own besides variables; clicking inside one calls `onSpot`. */
  spots?: readonly Spot[] | undefined;
  onSpot?: ((spot: Spot) => void) | undefined;
  /** Strikes the text through: the field belongs to a row that is not sent. */
  struck?: boolean | undefined;
  /** Masked like a password field, except the names of `{{variables}}`. */
  masked?: boolean;
  /** Takes focus as soon as it appears. Only used when the user just clicked something to type here. */
  autoFocus?: boolean;
  onEnter?: (() => void) | undefined;
  /** Returns `true` when the caller has handled the pasted text itself. */
  onPasteText?: ((text: string, input: HTMLTextAreaElement) => boolean) | undefined;
  onKeyDown?: ((event: KeyboardEvent<HTMLTextAreaElement>) => void) | undefined;
  className?: string | undefined;
  ref?: Ref<HTMLTextAreaElement | null>;
}

export interface Spot {
  from: number;
  to: number;
  /** A stretch that has a value, one still missing, or one that should become something else. */
  tone: 'known' | 'unknown' | 'suggest';
}

const MOST_ROWS = 8;
const NO_SPOTS: readonly Spot[] = [];
const NO_OFFERS: readonly Offer[] = [];

/**
 * A one-line input with highlighting and `{{variable}}` suggestions.
 *
 * What the user types lives in a real `<textarea>`, so input methods, undo and screen readers work as in any
 * input. The highlighting is an identical text layer underneath.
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
  /** `null` while the user has not entered the list. */
  const [pointed, setPointed] = useState<number | null>(null);
  const item = useContext(ItemContext);
  const { hover, leave, open: openCard, card } = useVariableCard(() => layer.current, variables);
  const dynamic = useDynamicVariables();
  const functions = useVariableFunctions();
  const list = useId();
  useImperativeHandle(ref, () => input.current as HTMLTextAreaElement, []);
  useRevealText(place, input);

  // The input can be drawn before settings have loaded.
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
  // If the field already is a complete choice, Enter and Tab keep it instead of switching to a longer
  // suggestion.
  const isWhole =
    caret !== null &&
    !typingName(value, caret) &&
    suggestions?.some((one) => one.toLowerCase() === value.trim().toLowerCase());
  /** The cursor can be outside the list. */
  const isFree = isOffering || isWhole;
  const current = Math.min(pointed ?? (isFree ? -1 : 0), rows.length - 1);
  // A table cell keeps a pasted multiline block verbatim, so a line break there is not a flaw.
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
    // Alt+Enter opens the variable's card; a press just outside a variable must not send the request.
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

  /** Keys that belong to the open suggestion list. */
  const navigate = (event: KeyboardEvent): boolean => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    const chosen = rows[current];
    // Past the end of the caller's list goes back to the input, so Enter is `onEnter` again.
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
  /** In a table a multiline value only unfolds while being edited. */
  const folded = plain && all > 1 && !focused;
  // Verbatim multiline text in a one-line field, like a pasted JSON block, has to be viewable too.
  const lines = folded || (!multiline && !plain) ? 1 : Math.min(MOST_ROWS, all);
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: only to know the mouse left; the variable card also opens by shortcut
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
        // biome-ignore lint/a11y/noAutofocus: the caller only turns it on when the user just opened this field to type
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

/** A value cell in a table: the row's name is the most sensible name for a variable. */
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
    // The variable name being typed right before the cursor must be readable. Otherwise two unclosed braces
    // are just a few characters of a password.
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
    // A cursor at the cut already belongs to the stretch before it.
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
      {/* The browser gives an empty last line no height. */}
      {text.endsWith('\n') && ' '}
    </>
  );
}

interface Piece {
  text: string;
  from: number;
  name?: string;
  spot?: Spot['tone'];
  /** Cut from the middle of a stretch of text. */
  continued?: boolean;
}

/** Cuts a plain stretch at both ends of the separately colored spots. */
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
