import {
  autocompletion,
  type CompletionSource,
  closeBrackets,
  closeBracketsKeymap,
  completionKeymap,
} from '@codemirror/autocomplete';
import {
  defaultKeymap,
  history,
  historyField,
  historyKeymap,
  indentWithTab,
} from '@codemirror/commands';
import {
  bracketMatching,
  codeFolding,
  foldGutter,
  foldKeymap,
  foldState,
  indentOnInput,
  indentUnit,
} from '@codemirror/language';
import { lintKeymap } from '@codemirror/lint';
import { highlightSelectionMatches, openSearchPanel, searchKeymap } from '@codemirror/search';
import {
  Annotation,
  Compartment,
  type EditorSelection,
  EditorState,
  type Extension,
  Prec,
  type Text,
} from '@codemirror/state';
import {
  type DecorationSet,
  drawSelection,
  dropCursor,
  EditorView,
  highlightActiveLine,
  highlightActiveLineGutter,
  highlightSpecialChars,
  keymap,
  lineNumbers,
  placeholder as placeholderText,
} from '@codemirror/view';
import { vim } from '@replit/codemirror-vim';
import clsx from 'clsx';
import {
  type CSSProperties,
  type Ref,
  useContext,
  useImperativeHandle,
  useLayoutEffect,
  useRef,
  useState,
} from 'react';
import { createPortal } from 'react-dom';
import type { EditorSettings, VisibleVariable } from '@/engine/api';
import { currentWorkspace } from '@/engine/client';
import { useSettings } from '@/state/settings';
import styles from './CodeEditor.module.css';
import { useDynamicVariables, useVariableFunctions } from './dynamic';
import { type FindHost, finding } from './find/extension';
import { FindPanel } from './find/FindPanel';
import { useKept } from './find/kept';
import { type FocusedText, fieldBefore, focusText } from './focused';
import { indentGuides } from './guides';
import { indentOf } from './indent';
import { type CodeLanguage, loadLanguage, readyLanguage } from './languages';
import { phrases } from './phrases';
import { ItemContext, useReveal } from './place';
import { readInstead } from './scriptValue';
import { selectionTooltip } from './selectionTooltip';
import { editorTheme } from './theme';
import { useSelectionMenu } from './useSelectionMenu';
import { useVariableCard } from './useVariableCard';
import { variableAtCaret, variableCompletion, variableMarks } from './variables';

interface Props {
  /** Tên của khung, cho trình đọc màn hình. */
  label: string;
  value: string;
  /** Thiếu thì chỉ đọc. */
  onChange?: ((value: string) => void) | undefined;
  language?: CodeLanguage;
  placeholder?: string;
  /**
   * Tên để nhớ chỗ đang đọc, vùng chọn và lịch sử hoàn tác, khi khung bị gỡ ra rồi gắn lại lúc
   * chuyển tab.
   */
  stateKey?: string;
  /** Địa chỉ của chữ này trong phần tử đang sửa, để kết quả tìm mở tới đúng dòng. */
  place?: string | undefined;
  /** Biến dùng được ở đây. Có thì tô màu và gợi ý `{{…}}`. */
  variables?: VisibleVariable[];
  /** Nguồn gợi ý riêng, ví dụ `pm.*` trong script. Phải giữ nguyên giữa các lần vẽ. */
  completions?: CompletionSource | undefined;
  /** Phần thêm riêng. Phải giữ nguyên giữa các lần vẽ. */
  extensions?: Extension;
  /** Cao theo nội dung thay vì lấp đầy khung chứa. */
  fit?: boolean;
  /** Xuống dòng khi hết chỗ. Thiếu thì theo cài đặt soạn thảo. */
  wrap?: boolean;
  className?: string;
  ref?: Ref<EditorView | null>;
}

/** Phím của Vim phải đứng trước mọi bộ phím khác thì mới được hỏi trước. */
const modal = new Compartment();
const language = new Compartment();
const preferences = new Compartment();
const variableSupport = new Compartment();
const extra = new Compartment();
const hint = new Compartment();

/** Thay đổi đến từ `value` chứ không phải do người dùng gõ. */
const fromOutside = Annotation.define<boolean>();

interface Saved {
  doc: Text;
  selection: EditorSelection;
  /** Giữ nguyên giá trị chứ không qua JSON: JSON bỏ mất những bước không đổi chữ. */
  history: unknown;
  folds: DecorationSet;
  scroll: ReturnType<EditorView['scrollSnapshot']>;
}

const REMEMBERED = 60;
const saved = new Map<string, Saved>();

export function CodeEditor(props: Props) {
  const { label, value, language: name = 'text', fit, wrap, className, ref } = props;
  const box = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const latest = useRef(props);
  latest.current = props;
  const settings = useSettings((state) => state.editor);
  const dynamic = useDynamicVariables();
  const functions = useVariableFunctions();
  const { variables, completions, extensions } = props;
  const item = useContext(ItemContext);
  const { hover, leave, open: openCard, card } = useVariableCard(() => box.current, variables);
  const read = (): FocusedText | null => {
    const now = view.current;
    if (!now) return null;
    const { onChange, language: kind } = latest.current;
    const range = () => now.state.selection.main;
    const put = (from: number, to: number, insert: string) => {
      now.dispatch({
        changes: { from, to, insert },
        selection: { anchor: from, head: from + insert.length },
        userEvent: 'input',
      });
      now.focus();
    };
    const replace = (text: string) => put(range().from, range().to, text);
    // Script không thay `{{biến}}`, nên cả chuỗi phải đổi thành một lời gọi.
    const useInScript = (name: string) => {
      const change = readInstead(now.state, range().from, range().to, name);
      if (change) put(change.from, change.to, change.insert);
      return change !== null;
    };
    const use = variables
      ? (name: string) => {
          replace(`{{${name}}}`);
          return true;
        }
      : kind === 'javascript'
        ? useInScript
        : undefined;
    return {
      element: now.contentDOM,
      item,
      selected: () => now.state.sliceDoc(range().from, range().to),
      hint: () => fieldBefore(now.state.sliceDoc(Math.max(0, range().from - 200), range().from)),
      replace: onChange ? replace : undefined,
      use: onChange ? use : undefined,
      variable: () => variableAtCaret(now),
      openCard: (place) => openCard(place, true),
    };
  };
  const { openMenu, menu } = useSelectionMenu(read);
  const [find, setFind] = useState<FindHost | null>(null);
  const latestRead = useRef(read);
  latestRead.current = read;

  // Dựng một lần. Những gì đổi sau đó được đưa vào qua các hiệu ứng phía dưới.
  // biome-ignore lint/correctness/useExhaustiveDependencies: giá trị mới nhất đọc qua `latest`
  useLayoutEffect(() => {
    if (!box.current) return;
    const { stateKey: own } = latest.current;
    const stateKey = own && `${currentWorkspace()} ${own}`;
    const old = stateKey ? saved.get(stateKey) : undefined;
    const next = new EditorView({
      parent: box.current,
      state: restore(old, value, [
        modal.of([]),
        base(latest),
        // Mở và đóng ô tìm xảy ra trong lúc khung soạn đang cập nhật, nên để React vẽ ở lượt sau.
        finding((host) => queueMicrotask(() => setFind(host))),
        language.of(readyLanguage(name) ?? []),
        preferences.of([]),
        variableSupport.of([]),
        extra.of([]),
        hint.of([]),
      ]),
      ...(old ? { scrollTo: old.scroll } : {}),
    });
    view.current = next;
    return () => {
      if (stateKey) keep(stateKey, next);
      next.destroy();
      view.current = null;
    };
  }, []);

  useImperativeHandle(ref, () => view.current as EditorView, []);

  useLayoutEffect(() => {
    const now = view.current;
    if (!now) return;
    const change = smallestChange(now.state.doc.toString(), value);
    if (change) now.dispatch({ changes: change, annotations: fromOutside.of(true) });
  }, [value]);

  useLayoutEffect(() => {
    view.current?.dispatch({
      effects: [
        modal.reconfigure(settings.vim ? vim({ status: true }) : []),
        preferences.reconfigure(fromSettings({ ...settings, wordWrap: wrap ?? settings.wordWrap })),
      ],
    });
  }, [settings, wrap]);

  useLayoutEffect(() => {
    let stale = false;
    const apply = (found: Extension) =>
      !stale && view.current?.dispatch({ effects: language.reconfigure(found) });
    const ready = readyLanguage(name);
    if (ready) apply(ready);
    else void loadLanguage(name).then(apply);
    return () => {
      stale = true;
    };
  }, [name]);

  useLayoutEffect(() => {
    const names = settings.variableSuggestions && variables;
    const sources = [
      completions,
      names ? variableCompletion(names, dynamic, functions) : undefined,
    ];
    const override = sources.filter((source) => source !== undefined);
    view.current?.dispatch({
      effects: variableSupport.reconfigure([
        variables ? variableMarks(variables) : [],
        variables && latest.current.onChange ? selectionTooltip(() => latestRead.current()) : [],
        autocompletion(override.length ? { override, icons: false } : { icons: false }),
      ]),
    });
  }, [variables, completions, dynamic, functions, settings.variableSuggestions]);

  useLayoutEffect(() => {
    view.current?.dispatch({ effects: extra.reconfigure(extensions ?? []) });
  }, [extensions]);

  const { placeholder } = props;
  useLayoutEffect(() => {
    const shown = placeholder ? placeholderText(placeholder) : [];
    view.current?.dispatch({ effects: hint.reconfigure(shown) });
  }, [placeholder]);

  useReveal(props.place, ({ from, to, focus }) => {
    const now = view.current;
    if (!now) return;
    const { length } = now.state.doc;
    const selection = { anchor: Math.min(from, length), head: Math.min(to, length) };
    now.dispatch({
      selection,
      effects: EditorView.scrollIntoView(selection.anchor, { y: 'center' }),
    });
    if (focus) now.focus();
  });

  const ownKeys = clsx(
    props.onChange && 'Mod+[ Mod+] Mod+Shift+K',
    props.onChange && name !== 'text' && 'Mod+/',
  );
  const look = {
    '--code-size': `${settings.fontSize}px`,
    '--code-font': settings.fontFamily
      ? `${JSON.stringify(settings.fontFamily)}, var(--font-mono)`
      : 'var(--font-mono)',
  } as CSSProperties;
  return (
    <>
      <section
        ref={box}
        aria-label={label}
        data-own-keys={ownKeys}
        className={clsx(styles.editor, fit && styles.fit, className)}
        style={look}
        onFocus={() => {
          const text = read();
          if (text) focusText(text);
        }}
        onContextMenu={openMenu}
        onMouseMove={hover}
        onMouseLeave={leave}
      />
      {card}
      {menu}
      {find &&
        createPortal(
          <FindPanel host={find} json={name === 'json'} readOnly={!props.onChange} />,
          find.dom,
        )}
    </>
  );
}

function base(latest: { current: Props }): Extension {
  const { label, onChange } = latest.current;
  return [
    highlightSpecialChars(),
    history(),
    drawSelection(),
    dropCursor(),
    codeFolding(),
    indentOnInput(),
    bracketMatching(),
    highlightActiveLine(),
    highlightActiveLineGutter(),
    highlightSelectionMatches(),
    indentGuides,
    editorTheme,
    phrases(),
    // Đưa lỗi ra ngoài như mọi lỗi khác, thay vì chỉ in vào console mà người dùng không thấy.
    EditorView.exceptionSink.of((error) => reportError(error)),
    EditorView.contentAttributes.of({ 'aria-label': label, spellcheck: 'false' }),
    onChange ? [] : [EditorState.readOnly.of(true)],
    EditorView.updateListener.of((update) => {
      if (!update.docChanged) return;
      if (update.transactions.every((one) => one.annotation(fromOutside))) return;
      latest.current.onChange?.(update.state.doc.toString());
    }),
    keymap.of([
      // Mod+Enter là gửi, không phải thêm dòng trống.
      ...defaultKeymap.filter(({ key }) => key !== 'Mod-Enter'),
      // Tổ hợp nhảy tới dòng trùng với gõ chữ có dấu trên một số bàn phím.
      ...searchKeymap.filter(({ key }) => key !== 'Mod-Alt-g'),
      { key: 'Mod-Alt-f', run: openReplace },
      ...historyKeymap,
      ...foldKeymap,
      ...completionKeymap,
      ...lintKeymap,
      indentWithTab,
    ]),
  ];
}

function openReplace(view: EditorView): boolean {
  // Chưa có gì để tìm thì con trỏ phải vào ô tìm trước.
  const hasSearch = !view.state.selection.main.empty || useKept.getState().search !== '';
  useKept.setState({ open: true, toReplace: hasSearch });
  return openSearchPanel(view);
}

function fromSettings(settings: EditorSettings): Extension {
  const { indent, wordWrap, lineNumbers: numbers } = settings;
  return [
    indentUnit.of(indentOf(settings)),
    EditorState.tabSize.of(indent),
    wordWrap ? EditorView.lineWrapping : [],
    numbers ? lineNumbers() : [],
    foldGutter({ openText: '⌄', closedText: '›' }),
    closing(settings),
  ];
}

const QUOTES = ['"', "'", '`'];
const BRACKETS = ['(', '[', '{'];

/** Tự đóng ngoặc và tự đóng dấu nháy là hai cài đặt, còn thư viện chỉ có một. */
function closing({ closeBrackets: brackets, closeQuotes: quotes }: EditorSettings): Extension {
  if (!brackets && !quotes) return [];
  const alone = [...(brackets ? [] : BRACKETS), ...(quotes ? [] : QUOTES)];
  const typeAlone = EditorView.inputHandler.of((view, from, to, text) => {
    const { state } = view;
    const { main } = state.selection;
    if (!alone.includes(text) || view.composing || from !== main.from || to !== main.to) {
      return false;
    }
    view.dispatch(state.replaceSelection(text), { userEvent: 'input.type', scrollIntoView: true });
    return true;
  });
  return [
    alone.length > 0 ? typeAlone : [],
    closeBrackets(),
    Prec.high(keymap.of(closeBracketsKeymap)),
  ];
}

/** Dựng lại trạng thái cũ nếu chữ vẫn y nguyên, không thì bắt đầu mới. */
function restore(old: Saved | undefined, doc: string, extensions: Extension): EditorState {
  if (old && old.doc.toString() === doc) {
    return EditorState.create({
      doc: old.doc,
      selection: old.selection,
      extensions: [
        historyField.init(() => old.history),
        foldState.init(() => old.folds),
        extensions,
      ],
    });
  }
  return EditorState.create({ doc, extensions });
}

function keep(key: string, view: EditorView): void {
  saved.delete(key);
  const { doc, selection } = view.state;
  saved.set(key, {
    doc,
    selection,
    history: view.state.field(historyField),
    folds: view.state.field(foldState),
    scroll: view.scrollSnapshot(),
  });
  const [oldest] = saved.keys();
  if (saved.size > REMEMBERED && oldest !== undefined) saved.delete(oldest);
}

/** Chỉ thay đoạn khác nhau, để con trỏ và chỗ đang đọc không nhảy. */
export function smallestChange(
  old: string,
  next: string,
): { from: number; to: number; insert: string } | null {
  if (old === next) return null;
  const most = Math.min(old.length, next.length);
  let start = 0;
  while (start < most && old[start] === next[start]) start++;
  let end = 0;
  while (end < most - start && old.at(-1 - end) === next.at(-1 - end)) end++;
  return { from: start, to: old.length - end, insert: next.slice(start, next.length - end) };
}
