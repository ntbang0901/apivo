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
import { Annotation, Compartment, EditorState, type Extension, Prec } from '@codemirror/state';
import {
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
import { discard } from './discard';
import { useDynamicVariables, useVariableFunctions } from './dynamic';
import { type Saved, savedState, saveState } from './editorStates';
import { type FindHost, finding } from './find/extension';
import { FindPanel } from './find/FindPanel';
import { useKept } from './find/kept';
import { type FocusedText, fieldBefore, focusText } from './focused';
import { indentGuides } from './guides';
import { indentOf } from './indent';
import { type CodeLanguage, loadLanguage, readyLanguage } from './languages';
import { lastScroll } from './lastScroll';
import { phrases } from './phrases';
import { ItemContext, useReveal } from './place';
import { readInstead } from './scriptValue';
import { selectionTooltip } from './selectionTooltip';
import { editorTheme } from './theme';
import { useSelectionMenu } from './useSelectionMenu';
import { useVariableCard } from './useVariableCard';
import { variableAtCaret, variableCompletion, variableMarks } from './variables';

interface Props {
  /** The editor's name, for screen readers. */
  label: string;
  value: string;
  /** Without it the editor is read only. */
  onChange?: ((value: string) => void) | undefined;
  language?: CodeLanguage;
  placeholder?: string;
  /**
   * The name under which the reading place, selection and undo history are remembered when the editor is
   * removed and reattached on a tab switch.
   */
  stateKey?: string;
  /** Address of this text in the item being edited, so a search result opens at the right line. */
  place?: string | undefined;
  /** Variables usable here. When present, `{{…}}` is highlighted and suggested. */
  variables?: VisibleVariable[];
  /** Own suggestion source, for example `pm.*` in scripts. Must stay the same across renders. */
  completions?: CompletionSource | undefined;
  /** Extra extensions. Must stay the same across renders. */
  extensions?: Extension;
  /** Grows with its content instead of filling its container. */
  fit?: boolean;
  /** Wraps at the edge. Without it the editor setting decides. */
  wrap?: boolean;
  className?: string;
  ref?: Ref<EditorView | null>;
}

/** Vim keys must come before every other keymap to be asked first. */
const modal = new Compartment();
const language = new Compartment();
const preferences = new Compartment();
const variableSupport = new Compartment();
const extra = new Compartment();
const hint = new Compartment();

/** The change comes from `value`, not from the user typing. */
const fromOutside = Annotation.define<boolean>();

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
    // Scripts do not substitute `{{variables}}`, so the whole string has to become a call.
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

  // Built once. Later changes are fed in through the effects below.
  // biome-ignore lint/correctness/useExhaustiveDependencies: the latest values are read through `latest`
  useLayoutEffect(() => {
    if (!box.current) return;
    const { stateKey: own } = latest.current;
    const stateKey = own && `${currentWorkspace()} ${own}`;
    const old = stateKey ? savedState(stateKey) : undefined;
    const scrolled = lastScroll(old?.scroll);
    const next = new EditorView({
      parent: box.current,
      state: restore(old, value, [
        scrolled.extension,
        modal.of([]),
        base(latest),
        // The search box opens and closes while the editor is updating, so React draws it on the next turn.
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
      if (stateKey) keep(stateKey, next, scrolled.of(next));
      discard(next);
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
    // Lets the error out like any other, instead of only printing it to a console the user never sees.
    EditorView.exceptionSink.of((error) => reportError(error)),
    EditorView.contentAttributes.of({ 'aria-label': label, spellcheck: 'false' }),
    onChange ? [] : [EditorState.readOnly.of(true)],
    EditorView.updateListener.of((update) => {
      if (!update.docChanged) return;
      if (update.transactions.every((one) => one.annotation(fromOutside))) return;
      latest.current.onChange?.(update.state.doc.toString());
    }),
    keymap.of([
      // Mod+Enter sends; it does not add a blank line.
      ...defaultKeymap.filter(({ key }) => key !== 'Mod-Enter'),
      // The go-to-line shortcut collides with typing accented letters on some keyboards.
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
  // With nothing to search for yet, the cursor has to go to the search box first.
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

/** Closing brackets and closing quotes are two settings, while the library has only one. */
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

/** Restores the old state if the text is unchanged, otherwise starts fresh. */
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

function keep(key: string, view: EditorView, scroll: Saved['scroll']): void {
  const { doc, selection } = view.state;
  saveState(key, {
    doc,
    selection,
    history: view.state.field(historyField),
    folds: view.state.field(foldState),
    scroll,
  });
}

/** Replaces only the differing stretch, so the cursor and reading place do not jump. */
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
