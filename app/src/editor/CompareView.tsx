import { yaml } from '@codemirror/lang-yaml';
import { MergeView } from '@codemirror/merge';
import { EditorState } from '@codemirror/state';
import { EditorView, lineNumbers } from '@codemirror/view';
import { type CSSProperties, useLayoutEffect, useRef } from 'react';
import { t } from '@/i18n';
import { useSettings } from '@/state/settings';
import styles from './CompareView.module.css';
import { phrases } from './phrases';
import { editorTheme } from './theme';

export interface Side {
  title: string;
  text: string;
}

/** Hai bản YAML cạnh nhau, những dòng khác nhau được tô màu. Chỉ để đọc. */
export function CompareView({ left, right }: { left: Side; right: Side }) {
  const box = useRef<HTMLDivElement>(null);
  const { fontSize, fontFamily } = useSettings((settings) => settings.editor);
  useLayoutEffect(() => {
    if (!box.current) return;
    const side = ({ title, text }: Side) => ({
      doc: text,
      extensions: [
        lineNumbers(),
        EditorView.lineWrapping,
        EditorState.readOnly.of(true),
        EditorView.contentAttributes.of({ 'aria-label': title }),
        yaml(),
        editorTheme,
        phrases(),
      ],
    });
    const view = new MergeView({
      parent: box.current,
      a: side(left),
      b: side(right),
      highlightChanges: true,
      collapseUnchanged: { margin: 3, minSize: 6 },
    });
    return () => view.destroy();
  }, [left, right]);
  const look = {
    '--code-size': `${fontSize}px`,
    '--code-font': fontFamily
      ? `${JSON.stringify(fontFamily)}, var(--font-mono)`
      : 'var(--font-mono)',
  } as CSSProperties;
  return (
    <section className={styles.compare} aria-label={t('So hai bản')} style={look}>
      <div className={styles.titles} aria-hidden>
        <span>{left.title}</span>
        <span>{right.title}</span>
      </div>
      <div ref={box} className={styles.sides} />
    </section>
  );
}
