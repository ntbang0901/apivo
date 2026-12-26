import { EditorView } from '@codemirror/view';
import { Braces } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { CodeEditor } from '@/editor/CodeEditor';
import { useRevealWithin } from '@/editor/place';
import type { ScriptPhase, Scripts } from '@/engine/api';
import { t } from '@/i18n';
import { useMemory } from '@/state/memory';
import { Button } from '@/ui/Button';
import { Menu } from '@/ui/Menu';
import { useFormatting } from './formatting';
import { FormatButton } from './formatting/FormatButton';
import styles from './ScriptsEditor.module.css';
import { scriptCompletion } from './scriptApi';
import { PHASE_KEY, useScriptPlace } from './scriptPlace';
import { snippetsFor } from './snippets';

interface Props {
  id: string;
  scripts: Scripts;
  onChange: (scripts: Scripts) => void;
  /** Folder và collection chạy script của mình quanh từng request bên trong. */
  forGroup?: boolean;
}

const PHASES: ScriptPhase[] = ['beforeRequest', 'afterResponse'];

/** Script có thể đã được sửa ngắn đi sau lần chạy. */
function goToLine(view: EditorView, line: number): void {
  const { doc } = view.state;
  const { from, text } = doc.line(Math.min(line, doc.lines));
  const anchor = from + text.length - text.trimStart().length;
  view.dispatch({
    selection: { anchor },
    effects: EditorView.scrollIntoView(anchor, { y: 'center' }),
  });
  view.focus();
}

export function ScriptsEditor({ id, scripts, onChange, forGroup = false }: Props) {
  const [phase, setPhase] = useMemory<ScriptPhase>(PHASE_KEY, 'beforeRequest', 'app');
  const view = useRef<EditorView | null>(null);
  useFormatting(id, view, 'javascript');
  const place = useScriptPlace((state) => state.place);
  useEffect(() => {
    if (place?.id !== id || place.phase !== phase || !view.current) return;
    goToLine(view.current, place.line);
    useScriptPlace.setState({ place: null });
  }, [place, id, phase]);
  useRevealWithin('/scripts', (rest) => setPhase(rest as ScriptPhase));
  const names: Record<ScriptPhase, string> = {
    beforeRequest: t('Trước khi gửi'),
    afterResponse: t('Sau khi nhận'),
  };
  const hints: Record<ScriptPhase, string> = {
    beforeRequest: forGroup
      ? t('Chạy trước script của từng request bên trong. Sửa được request sắp gửi.')
      : t('Chạy trước khi gửi. Sửa được request, đặt được biến.'),
    afterResponse: forGroup
      ? t('Chạy trước script của từng request bên trong, sau khi có response.')
      : t('Chạy sau khi có response. Viết phép kiểm tra ở đây.'),
  };
  const insert = (code: string) => {
    const editor = view.current;
    if (!editor) return;
    const { from, to } = editor.state.selection.main;
    editor.dispatch({
      changes: { from, to, insert: code },
      selection: { anchor: from + code.length },
      scrollIntoView: true,
    });
    editor.focus();
  };
  return (
    <div className={styles.editor}>
      <div className={styles.side}>
        <div role="tablist" aria-label={t('Lúc chạy script')} className={styles.phases}>
          {PHASES.map((one) => (
            <button
              key={one}
              type="button"
              role="tab"
              aria-selected={one === phase}
              className={styles.phase}
              onClick={() => setPhase(one)}
            >
              {names[one]}
              {scripts[one].trim() && <span className={styles.dot} />}
            </button>
          ))}
        </div>
        <p className={styles.hint}>{hints[phase]}</p>
        <Menu
          items={() =>
            snippetsFor(phase).map(({ title, snippets }) => ({
              label: title,
              items: snippets.map((snippet) => ({
                label: snippet.title,
                onSelect: () => insert(snippet.code),
              })),
            }))
          }
        >
          <Button size="sm" icon={Braces} className={styles.insert}>
            {t('Chèn mẫu')}
          </Button>
        </Menu>
        {scripts[phase].trim() && <FormatButton id={id} className={styles.format} />}
      </div>
      <CodeEditor
        key={phase}
        ref={view}
        label={names[phase]}
        value={scripts[phase]}
        onChange={(code) => onChange({ ...scripts, [phase]: code })}
        language="javascript"
        completions={scriptCompletion}
        stateKey={`${id} ${phase}`}
        place={`/scripts/${phase}`}
        placeholder={
          phase === 'beforeRequest'
            ? "pm.environment.set('now', Date.now());"
            : "pm.test('200', () => pm.response.to.have.status(200));"
        }
        className={styles.code}
      />
    </div>
  );
}
