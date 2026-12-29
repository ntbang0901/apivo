import type { EditorView } from '@codemirror/view';
import { Braces } from 'lucide-react';
import { useMemo, useRef } from 'react';
import { CodeEditor } from '@/editor/CodeEditor';
import { useRevealWithin } from '@/editor/place';
import type { ScriptPhase, Scripts } from '@/engine/api';
import { t } from '@/i18n';
import { useMemory } from '@/state/memory';
import { SearchSelect } from '@/ui/SearchSelect';
import { useFormatting } from './formatting';
import { FormatButton } from './formatting/FormatButton';
import { useScriptDocs } from './jsdoc/useScriptDocs';
import styles from './ScriptsEditor.module.css';
import { scriptCompletion } from './scriptApi';
import { scriptLint } from './scriptLint';
import { snippetsFor } from './snippets';

interface Props {
  id: string;
  scripts: Scripts;
  onChange: (scripts: Scripts) => void;
  /** Folders and collections run their scripts around each request inside. */
  forGroup?: boolean;
}

const PHASES: ScriptPhase[] = ['beforeRequest', 'afterResponse'];

export function ScriptsEditor({ id, scripts, onChange, forGroup = false }: Props) {
  const [phase, setPhase] = useMemory<ScriptPhase>('script phase', 'beforeRequest', 'app');
  const view = useRef<EditorView | null>(null);
  useFormatting(id, view, 'javascript');
  const docs = useScriptDocs(id, phase, scripts);
  const extensions = useMemo(() => [docs, scriptLint(phase)], [docs, phase]);
  useRevealWithin('/scripts', (rest) => setPhase(rest as ScriptPhase));
  const names: Record<ScriptPhase, string> = {
    beforeRequest: t('Pre-request'),
    afterResponse: t('Post-response'),
  };
  const hints: Record<ScriptPhase, string> = {
    beforeRequest: forGroup
      ? t(
          'Runs before the script of each request inside. It can change the request about to be sent.',
        )
      : t('Runs before sending. It can change the request and set variables.'),
    afterResponse: forGroup
      ? t('Runs before the script of each request inside, once there is a response.')
      : t('Runs once there is a response. Write your tests here.'),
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
        <div role="tablist" aria-label={t('When to run')} className={styles.phases}>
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
        <SearchSelect
          label={t('Insert snippet')}
          search={t('Search snippets')}
          nothing={t('No snippet matches')}
          value=""
          groups={snippetsFor(phase).map(({ title, snippets }) => ({
            label: title,
            // Also findable by function names in the code, like `setNextRequest`.
            options: snippets.map(({ title, code }) => ({
              value: code,
              label: title,
              keywords: code,
            })),
          }))}
          onChange={insert}
          display={
            <span className={styles.insertName}>
              <Braces size={13} aria-hidden /> {t('Insert snippet')}
            </span>
          }
          className={styles.insert}
        />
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
        extensions={extensions}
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
