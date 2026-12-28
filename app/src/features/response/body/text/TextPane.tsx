import { foldEffect, foldState } from '@codemirror/language';
import { EditorSelection, EditorState, type StateEffect } from '@codemirror/state';
import { type DecorationSet, EditorView } from '@codemirror/view';
import { type Ref, useImperativeHandle, useLayoutEffect, useRef } from 'react';
import { type CodeLanguage, loadLanguage, readyLanguage } from '@/editor/languages';
import { t } from '@/i18n';
import { useSettings } from '@/state/settings';
import { toastError } from '@/ui/toast';
import type { BodyText } from '../bodyText';
import { useCodeLook } from './codeLook';
import styles from './TextPane.module.css';
import {
  callbacks,
  language,
  linkAt,
  markup,
  preferences,
  reading,
  viewerExtensions,
} from './viewer';

/** Một chỗ trong chữ: dòng tính từ 1, cột là số ký tự đứng trước. */
export interface Place {
  line: number;
  column: number;
}

interface Props {
  label: string;
  text: BodyText;
  /** Chỉ hiện chừng này phần đầu. */
  shown: number;
  language: CodeLanguage;
  wrap: boolean;
  onPlace: (place: Place) => void;
  onLink: (url: string) => void;
  /** Đã đổ xong những phần cần hiện. */
  onReady: () => void;
  ref: Ref<EditorView | null>;
}

/** Chỉ nhớ chỗ đang đọc. Chữ lấy lại từ `BodyText`, để không có bản nào sống lâu hơn body. */
interface Saved {
  poured: number;
  head: number;
  folds: ReturnType<EditorState['field']>;
  scroll: ReturnType<EditorView['scrollSnapshot']>;
}

/** Chỗ đang đọc, để đổi mục rồi quay lại không phải tìm lại từ đầu. */
const saved = new Map<string, Saved>();
const KEPT = 50;

const nextFrame = () => new Promise((done) => requestAnimationFrame(done));

/** Chữ của body, đổ vào từng phần để giao diện không đứng lại. Mỗi `text` cần một `key` riêng. */
export function TextPane(props: Props) {
  const { label, text, shown, language: name, wrap, ref } = props;
  const box = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const poured = useRef(0);
  /** Chỗ đọc đã nhớ, đợi chữ đổ vào đủ rồi mới đặt lại được. */
  const pending = useRef<Saved | null>(null);
  const latest = useRef(props);
  latest.current = props;
  const lineNumbers = useSettings((state) => state.editor.lineNumbers);
  const look = useCodeLook();

  // biome-ignore lint/correctness/useExhaustiveDependencies: dựng một lần cho mỗi `text`
  useLayoutEffect(() => {
    if (!box.current) return;
    const old = saved.get(text.key);
    // Chữ còn trong bộ nhớ thì khung dựng lại có ngay mọi thứ, không nháy trống.
    const ready = old ? textAt(text, old.poured) : null;
    const first = old || !text.parts ? (ready ?? '') : text.part(0);
    poured.current = ready !== null ? (old?.poured ?? 0) : 0;
    if (!old && typeof first === 'string' && text.parts) poured.current = 1;
    pending.current = ready === null ? (old ?? null) : null;
    const extensions = [
      // Bật xuống dòng sau khi đã dựng xong thì một dòng vài MB phải xếp lại từ đầu.
      viewerExtensions(label, reading(wrap, lineNumbers)),
      old && ready !== null ? foldState.init(() => old.folds as never) : [],
    ];
    const state = EditorState.create({
      doc: typeof first === 'string' ? first : '',
      ...(old && ready !== null ? { selection: EditorSelection.cursor(old.head) } : {}),
      extensions,
    });
    const next = new EditorView({
      parent: box.current,
      state,
      ...(old && ready !== null ? { scrollTo: old.scroll } : {}),
    });
    next.dispatch({ effects: callbacks.reconfigure(listeners(latest)) });
    view.current = next;
    return () => {
      // Chưa kịp về chỗ cũ thì chỗ đang đứng không đáng nhớ.
      if (!pending.current) keep(text.key, next, poured.current);
      next.destroy();
      view.current = null;
    };
  }, []);

  useImperativeHandle(ref, () => view.current as EditorView, []);

  useLayoutEffect(() => {
    let stale = false;
    const pour = async () => {
      while (poured.current < Math.min(shown, text.parts)) {
        const part = await text.part(poured.current);
        const now = view.current;
        if (stale || !now) return;
        now.dispatch({ changes: { from: now.state.doc.length, insert: part } });
        poured.current++;
        const old = pending.current;
        if (old && poured.current >= old.poured) {
          pending.current = null;
          goBack(now, old);
        }
        await nextFrame();
      }
      if (!stale) latest.current.onReady();
    };
    pour().catch((error) => toastError(t('Chưa đọc hết được body'), error));
    return () => {
      stale = true;
    };
  }, [text, shown]);

  const isFirst = useRef(true);
  useLayoutEffect(() => {
    if (isFirst.current) {
      isFirst.current = false;
      return;
    }
    view.current?.dispatch({ effects: preferences.reconfigure(reading(wrap, lineNumbers)) });
  }, [wrap, lineNumbers]);

  useLayoutEffect(() => {
    let stale = false;
    const isMarkup = name === 'html' || name === 'xml';
    const apply = (found: ReturnType<typeof readyLanguage>) =>
      !stale &&
      view.current?.dispatch({
        effects: language.reconfigure([found ?? [], markup.of(isMarkup)]),
      });
    const ready = readyLanguage(name);
    if (ready) apply(ready);
    else void loadLanguage(name).then(apply);
    return () => {
      stale = true;
    };
  }, [name]);

  return (
    <section
      ref={box}
      aria-label={label}
      className={styles.pane}
      style={look}
      // Vòng quanh khung chỉ để cho người đi bằng phím biết mình đang ở đây.
      onPointerDown={({ currentTarget }) => {
        currentTarget.dataset.pointed = '';
      }}
      onBlur={({ currentTarget, relatedTarget }) => {
        if (!currentTarget.contains(relatedTarget)) delete currentTarget.dataset.pointed;
      }}
    />
  );
}

function listeners(latest: { current: Props }) {
  return [
    EditorView.updateListener.of(({ selectionSet, state }) => {
      if (!selectionSet) return;
      const { head } = state.selection.main;
      const line = state.doc.lineAt(head);
      latest.current.onPlace({ line: line.number, column: head - line.from });
    }),
    EditorView.domEventHandlers({
      mousedown(event, view) {
        if (event.button !== 0 || !(event.metaKey || event.ctrlKey)) return false;
        const at = view.posAtCoords(event);
        const link = at === null ? undefined : linkAt(view, at);
        if (!link) return false;
        event.preventDefault();
        latest.current.onLink(link.url);
        return true;
      },
    }),
  ];
}

/** Chữ của `count` phần đầu, `null` khi có phần phải đọc lại. */
function textAt(text: BodyText, count: number): string | null {
  const parts: string[] = [];
  for (let index = 0; index < count; index++) {
    const part = text.part(index);
    if (typeof part !== 'string') {
      // Việc đọc đã bắt đầu, lỗi thì lượt đổ chữ báo.
      part.catch(() => {});
      return null;
    }
    parts.push(part);
  }
  return parts.join('');
}

function goBack(view: EditorView, { head, folds, scroll }: Saved): void {
  const found: StateEffect<unknown>[] = [scroll];
  (folds as DecorationSet | undefined)?.between(0, view.state.doc.length, (from, to) => {
    found.push(foldEffect.of({ from, to }));
  });
  view.dispatch({ selection: EditorSelection.cursor(head), effects: found });
}

function keep(key: string, view: EditorView, poured: number): void {
  const { selection } = view.state;
  saved.delete(key);
  saved.set(key, {
    poured,
    head: selection.main.head,
    folds: view.state.field(foldState, false),
    scroll: view.scrollSnapshot(),
  });
  const [oldest] = saved.keys();
  if (saved.size > KEPT && oldest !== undefined) saved.delete(oldest);
}
