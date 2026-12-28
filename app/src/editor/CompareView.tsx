import { yaml } from '@codemirror/lang-yaml';
import { type Chunk, getChunks, MergeView, unifiedMergeView } from '@codemirror/merge';
import { EditorState, type Extension } from '@codemirror/state';
import { EditorView, lineNumbers } from '@codemirror/view';
import {
  type CSSProperties,
  type Ref,
  useEffect,
  useImperativeHandle,
  useLayoutEffect,
  useRef,
  useState,
} from 'react';
import { t } from '@/i18n';
import { useSettings } from '@/state/settings';
import styles from './CompareView.module.css';
import { type LineRange, skipped } from './compareLines';
import { type CodeLanguage, loadLanguage, readyLanguage } from './languages';
import { phrases } from './phrases';
import { flash } from './place';
import { editorTheme } from './theme';

export interface Side {
  title: string;
  text: string;
  /** Những đoạn dòng có khác cũng không tính, kể cả hai đầu, đếm từ 1. */
  skipped?: LineRange[];
}

export type CompareLayout = 'columns' | 'lines';

export interface CompareHandle {
  /** Tới chỗ khác kế tiếp (`1`) hoặc trước đó (`-1`), hết thì vòng lại. */
  step(by: 1 | -1): void;
  /** Tới một dòng. `null` khi bên đó không có dòng nào ứng với chỗ này. */
  goTo(left: number | null, right: number | null): void;
  /** Đưa một dòng của bản bên phải vào giữa khung. Chỉ cuộn khung này, không cuộn trang chứa nó. */
  bring(line: number): void;
}

interface Props {
  left: Side;
  right: Side;
  /** Hai cột cạnh nhau, hoặc một cột với dòng cũ nằm trên dòng mới. */
  layout?: CompareLayout;
  language?: CodeLanguage;
  /** Không khung viền, cho nơi mà khung chứa đã có viền. */
  bare?: boolean;
  /** Nơi chứa đã tự ghi tên hai bản ở trên. */
  untitled?: boolean;
  ref?: Ref<CompareHandle | null>;
}

interface Shown {
  left: EditorView | null;
  right: EditorView;
  chunks: () => readonly Chunk[];
  destroy: () => void;
}

/** Hai bản quá khác nhau thì so từng ký tự rất lâu, nên bỏ cuộc sớm và tô cả đoạn. */
const EFFORT = { scanLimit: 1_000, timeout: 400 };
const FOLD = { margin: 3, minSize: 6 };

/** Hai bản chữ đặt cạnh nhau, những dòng khác nhau được tô màu. Chỉ để đọc. */
export function CompareView(props: Props) {
  const { left, right, layout = 'columns', language = 'yaml', bare = false, ref } = props;
  const box = useRef<HTMLDivElement>(null);
  const shown = useRef<Shown | null>(null);
  const at = useRef(-1);
  const colors = useLanguage(language);
  const { fontSize, fontFamily } = useSettings((settings) => settings.editor);
  useLayoutEffect(() => {
    if (!box.current) return;
    at.current = -1;
    const show = layout === 'columns' ? asColumns : asLines;
    const next = show(box.current, left, right, colors);
    shown.current = next;
    return () => next.destroy();
  }, [left, right, layout, colors]);
  useImperativeHandle(ref, () => ({
    step(by) {
      const view = shown.current;
      const chunks = view?.chunks() ?? [];
      for (let tried = 0; view && tried < chunks.length; tried++) {
        const from = at.current < 0 && by < 0 ? 0 : at.current;
        at.current = (from + by + chunks.length) % chunks.length;
        const chunk = chunks[at.current];
        if (!chunk || isSkipped(view, chunk, left, right)) continue;
        reveal(view, chunk.fromA, chunk.fromB);
        return;
      }
    },
    goTo(leftLine, rightLine) {
      const view = shown.current;
      if (!view) return;
      const original = view.left?.state.doc;
      const a =
        original && leftLine ? original.line(Math.min(leftLine, original.lines)).from : null;
      const { doc } = view.right.state;
      const b = rightLine ? doc.line(Math.min(rightLine, doc.lines)).from : null;
      const chunks = view.chunks();
      const isIn = (one: Chunk) =>
        b === null
          ? lineOf(left.text, one.fromA) <= (leftLine ?? 0) &&
            (leftLine ?? 0) <= lineOf(left.text, Math.max(one.fromA, one.endA))
          : one.fromB <= b && b <= Math.max(one.fromB, one.endB);
      at.current = chunks.findIndex(isIn);
      const near = chunks[at.current];
      reveal(view, a ?? near?.fromA ?? 0, b ?? near?.fromB ?? 0);
    },
    bring(line) {
      const editor = shown.current?.right;
      const frame = box.current;
      if (!editor || !frame) return;
      const { doc } = editor.state;
      const at = doc.line(Math.min(line, doc.lines)).from;
      // Dòng cũ nằm chung khối với dòng mới và đứng trên nó, nên phải canh theo đáy khối.
      const scroll = () => {
        frame.scrollTop = editor.lineBlockAt(at).bottom - frame.clientHeight * 0.75;
      };
      scroll();
      // Chiều cao của những dòng chưa vẽ mới chỉ là số đoán, vẽ xong thì canh lại.
      requestAnimationFrame(() => editor.dom.isConnected && scroll());
    },
  }));
  const look = {
    '--code-size': `${fontSize}px`,
    '--code-font': fontFamily
      ? `${JSON.stringify(fontFamily)}, var(--font-mono)`
      : 'var(--font-mono)',
  } as CSSProperties;
  return (
    <section
      className={styles.compare}
      aria-label={t('Compare versions')}
      data-bare={bare || undefined}
      data-layout={layout}
      style={look}
    >
      {layout === 'columns' && !props.untitled && (
        <div className={styles.titles} aria-hidden>
          <span title={left.title}>{left.title}</span>
          <span title={right.title}>{right.title}</span>
        </div>
      )}
      <div ref={box} className={styles.sides} />
    </section>
  );
}

const YAML = yaml();

/** Tô màu tới sau cũng được, hai bản chữ thì phải thấy ngay. */
function useLanguage(language: CodeLanguage): Extension {
  const ready = language === 'yaml' ? YAML : readyLanguage(language);
  const [loaded, setLoaded] = useState<{ language: CodeLanguage; colors: Extension } | null>(null);
  useEffect(() => {
    if (ready) return;
    let isStale = false;
    loadLanguage(language).then((colors) => !isStale && setLoaded({ language, colors }));
    return () => {
      isStale = true;
    };
  }, [language, ready]);
  return ready ?? (loaded?.language === language ? loaded.colors : NOTHING);
}
const NOTHING: Extension = [];

const reading = (title: string, colors: Extension): Extension => [
  lineNumbers(),
  EditorView.lineWrapping,
  EditorState.readOnly.of(true),
  EditorView.contentAttributes.of({ 'aria-label': title }),
  colors,
  editorTheme,
  phrases(),
];

function asColumns(parent: HTMLElement, left: Side, right: Side, colors: Extension): Shown {
  const side = ({ title, text, skipped: ranges = [] }: Side) => ({
    doc: text,
    extensions: [reading(title, colors), skipped(ranges)],
  });
  const view = new MergeView({
    parent,
    a: side(left),
    b: side(right),
    highlightChanges: true,
    collapseUnchanged: FOLD,
    diffConfig: EFFORT,
  });
  return {
    left: view.a,
    right: view.b,
    chunks: () => view.chunks,
    destroy: () => view.destroy(),
  };
}

function asLines(parent: HTMLElement, left: Side, right: Side, colors: Extension): Shown {
  const view = new EditorView({
    parent,
    doc: right.text,
    extensions: [
      reading(right.title, colors),
      skipped(right.skipped ?? []),
      unifiedMergeView({
        original: left.text,
        mergeControls: false,
        highlightChanges: true,
        collapseUnchanged: FOLD,
        diffConfig: EFFORT,
      }),
    ],
  });
  return {
    left: null,
    right: view,
    chunks: () => getChunks(view.state)?.chunks ?? [],
    destroy: () => view.destroy(),
  };
}

const lineOf = (text: string, at: number): number => {
  let line = 1;
  for (let next = text.indexOf('\n'); next >= 0 && next < at; next = text.indexOf('\n', next + 1)) {
    line += 1;
  }
  return line;
};

/** Cả đoạn này là những dòng được bỏ qua, nên đi tới nó chỉ làm mất công. */
function isSkipped({ right: view }: Shown, chunk: Chunk, left: Side, right: Side): boolean {
  const covers = (ranges: LineRange[] = [], from: number, to: number) =>
    ranges.some(([first, last]) => first <= from && to <= last);
  const isEmptyA = chunk.fromA === chunk.toA;
  const isEmptyB = chunk.fromB === chunk.toB;
  const { doc } = view.state;
  const inA = covers(
    left.skipped,
    lineOf(left.text, chunk.fromA + 1),
    lineOf(left.text, chunk.endA),
  );
  const inB = covers(
    right.skipped,
    doc.lineAt(Math.min(chunk.fromB, doc.length)).number,
    doc.lineAt(Math.min(chunk.endB, doc.length)).number,
  );
  return (isEmptyA || inA) && (isEmptyB || inB);
}

function reveal(view: Shown, a: number, b: number): void {
  for (const [editor, at] of [
    [view.left, a],
    [view.right, b],
  ] as const) {
    if (!editor) continue;
    const anchor = Math.min(at, editor.state.doc.length);
    editor.dispatch({
      selection: { anchor },
      effects: EditorView.scrollIntoView(anchor, { y: 'center' }),
    });
    // Khung soạn vẽ dòng mới sau khi cuộn tới.
    requestAnimationFrame(() => {
      if (!editor.dom.isConnected) return;
      const { node } = editor.domAtPos(anchor);
      const line = (node instanceof Element ? node : node.parentElement)?.closest('.cm-line');
      if (line) flash(line);
    });
  }
}
