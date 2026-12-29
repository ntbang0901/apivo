import type { EditorView } from '@codemirror/view';
import { FileCode, RotateCcw, Save } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { CodeEditor } from '@/editor/CodeEditor';
import type { CodeLanguage } from '@/editor/languages';
import { flash } from '@/editor/place';
import type { Finding } from '@/engine/api';
import { call } from '@/engine/client';
import { useFilePlace } from '@/features/parts/openFile';
import { useRefreshed } from '@/features/parts/useLoaded';
import { sentence, t } from '@/i18n';
import { Safe } from '@/shell/Safe';
import type { TabData } from '@/state/tabs';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import styles from './files.module.css';
import { isDirty, keep, load, save, type, useFiles } from './state';

/** Checks after this long without typing. */
const CHECK_AFTER = 300;

function languageOf(path: string): CodeLanguage {
  if (/\.ya?ml$/i.test(path)) return 'yaml';
  if (/\.json$/i.test(path)) return 'json';
  if (/\.(js|mjs|cjs)$/i.test(path)) return 'javascript';
  return 'text';
}

/** Moves the cursor to a line and flashes it. */
function goTo(view: EditorView, line: number): void {
  const at = view.state.doc.line(Math.max(1, Math.min(line, view.state.doc.lines))).from;
  view.dispatch({ selection: { anchor: at }, scrollIntoView: true });
  view.focus();
  requestAnimationFrame(() => {
    const { node } = view.domAtPos(at);
    const shown = (node instanceof Element ? node : node.parentElement)?.closest('.cm-line');
    if (shown) flash(shown);
  });
}

/** Edits a workspace file's text directly, including a broken one. */
export function FileTab({ tab }: { tab: TabData }) {
  const path = tab.id;
  const file = useFiles((state) => state.open[path]);
  const view = useRef<EditorView>(null);
  const asked = useFilePlace();
  const text = file?.text ?? '';
  const isRead = file !== undefined && file.revision !== '';
  useEffect(() => void load(path), [path]);
  useEffect(() => {
    if (!isRead || asked.path !== path || !view.current) return;
    if (asked.line === null) view.current.focus();
    else goTo(view.current, asked.line);
    useFilePlace.setState({ path: null, line: null });
  }, [isRead, asked, path]);
  const checked = useRefreshed(
    isRead ? `${path}\n${text}` : null,
    async () => ({ text, findings: await call('file.check', { path, text }) }),
    CHECK_AFTER,
  );
  const { value: answer } = checked;
  const findings = answer?.findings ?? [];
  useEffect(() => {
    if (!answer) return;
    const isSafe = answer.findings.every(({ code }) => code !== 'secretInFile');
    keep(path, isSafe ? answer.text : null);
  }, [answer, path]);
  const dirty = isDirty(file);

  return (
    <section
      className={styles.tab}
      aria-label={path}
      onKeyDown={(event) => {
        if (event.nativeEvent.isComposing || event.key.toLowerCase() !== 's') return;
        if (!(event.metaKey || event.ctrlKey) || event.shiftKey || event.altKey) return;
        event.preventDefault();
        void save(path);
      }}
    >
      <div className={styles.head}>
        <h2 className={styles.path}>{path}</h2>
        <span className={styles.state} role="status">
          {dirty ? t('Unsaved') : ''}
        </span>
        <Button size="sm" icon={RotateCcw} disabled={!dirty} onClick={() => void load(path, true)}>
          {t('Discard edits')}
        </Button>
        <Button
          size="sm"
          variant="primary"
          icon={Save}
          shortcut="Mod+S"
          busy={file?.saving ?? false}
          disabled={!dirty}
          onClick={() => void save(path)}
        >
          {t('Save')}
        </Button>
      </div>
      {file?.problem && <Banner kind="error">{sentence(file.problem)}</Banner>}
      {file?.outside && (
        <Banner
          kind="warn"
          actions={
            <>
              <Button size="sm" onClick={() => void load(path, true)}>
                {t('Load the file on disk')}
              </Button>
              <Button size="sm" variant="danger" onClick={() => void save(path, true)}>
                {t('Overwrite')}
              </Button>
            </>
          }
        >
          {t('The file changed on disk while you were editing.')}
        </Banner>
      )}
      {isRead && (
        <Safe place="file editor">
          <CodeEditor
            ref={view}
            label={path}
            value={text}
            onChange={(next) => type(path, next)}
            language={languageOf(path)}
            stateKey={`file ${path}`}
            className={styles.editor}
          />
        </Safe>
      )}
      <Findings findings={findings} onGo={(line) => view.current && goTo(view.current, line)} />
    </section>
  );
}

function Findings({ findings, onGo }: { findings: Finding[]; onGo: (line: number) => void }) {
  if (!findings.length) return null;
  return (
    <ul className={styles.findings} aria-label={t('Things to fix in this file')}>
      {findings.map(({ code, message, line }) => (
        <li key={`${code} ${line} ${message}`}>
          <button type="button" onClick={() => onGo(line ?? 1)}>
            {line ? <span className={styles.line}>{t('line {line}', { line })}</span> : null}
            {sentence(message)}
          </button>
        </li>
      ))}
    </ul>
  );
}

export function FileLabel({ tab }: { tab: TabData }) {
  const dirty = useFiles((state) => isDirty(state.open[tab.id]));
  return (
    <>
      <FileCode size={14} aria-hidden />
      <span className={styles.tabName}>{tab.id.split('/').pop()}</span>
      {dirty && (
        <span className={styles.dot}>
          <span className="sr-only">{t('Unsaved')}</span>
        </span>
      )}
    </>
  );
}
