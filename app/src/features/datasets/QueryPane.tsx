import { setDiagnostics } from '@codemirror/lint';
import { Prec } from '@codemirror/state';
import { type EditorView, keymap } from '@codemirror/view';
import { Play, RotateCcw, Save, Wand2 } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { Group, Panel } from 'react-resizable-panels';
import { CodeEditor } from '@/editor/CodeEditor';
import type { DatasetDoc, DatasetTrouble } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { editDoc, useDocs } from '@/state/docs';
import { useActiveEnvironment, useVariables } from '@/state/variables';
import { VAULT } from '@/state/vault';
import { Button } from '@/ui/Button';
import { Divider } from '@/ui/Divider';
import { TextField } from '@/ui/TextField';
import { attempt } from '../parts/items';
import { freeViewName, namesIn } from './actions';
import { askName } from './askName';
import { saveView } from './parts';
import styles from './QueryPane.module.css';
import { ResultTable } from './ResultTable';
import { runQuery } from './run';
import { useSaveKeys } from './saveKeys';
import { countPlaceholders, offsetOf, sqlCompletions, type Table } from './sql';
import { type Picked, runKey, useDatasets, useDraft, writeDraft } from './state';

const CHECK_AFTER = 600;

interface Props {
  id: string;
  doc: DatasetDoc;
  part: Extract<Picked, { kind: 'view' | 'draft' }>;
}

/** The SQL box on top, results below. */
export function QueryPane({ id, doc, part }: Props) {
  const view = part.kind === 'view' ? doc.views.find((one) => one.id === part.id) : undefined;
  const draft = useDraft(id);
  const sql = view?.query ?? draft;
  const key = runKey(id, part);
  const run = useDatasets(({ runs }) => runs[key]);
  const shapes = useDatasets(({ shapes }) => shapes[id]);
  const savedQuery = useDocs(({ docs }) => {
    const saved = docs[id]?.saved?.doc;
    return saved?.kind === 'dataset' && view
      ? saved.views.find((one) => one.id === view.id)?.query
      : undefined;
  });
  const visible = useVariables(id);
  // SQL only substitutes variables, not dataset names, and does not read the vault directly.
  const variables = useMemo(
    () =>
      visible.filter(({ origin, name }) => origin !== 'dataset' && !name.startsWith(`${VAULT}:`)),
    [visible],
  );
  const environment = useActiveEnvironment();
  const [params, setParams] = useState<string[]>(run?.params ?? []);
  const wanted = useMemo(() => countPlaceholders(sql), [sql]);
  const editor = useRef<EditorView | null>(null);

  const write = (next: string) => {
    if (!view) return writeDraft(id, next);
    editDoc<'dataset'>(id, ({ views }) => ({
      views: views.map((one) => (one.id === view.id ? { ...one, query: next } : one)),
    }));
  };
  const values = Array.from({ length: wanted }, (_, at) => params[at] ?? '');
  const go = () => {
    if (sql.trim()) void runQuery(id, key, { sql }, values);
  };
  const latest = useRef(go);
  latest.current = go;

  const tables: Table[] = doc.sources.map((source) => ({
    name: source.name,
    columns: shapes?.[source.id]?.columns.map(({ name }) => name) ?? [],
  }));
  const known = JSON.stringify(tables);
  const completions = useMemo(() => sqlCompletions(JSON.parse(known) as Table[]), [known]);
  const keys = useMemo(
    () =>
      Prec.highest(
        keymap.of([
          {
            key: 'Mod-Enter',
            run: () => {
              latest.current();
              return true;
            },
          },
        ]),
      ),
    [],
  );

  // Underlines the error while typing, without waiting for Run.
  const [trouble, setTrouble] = useState<{ sql: string; found: DatasetTrouble | null }>();
  // biome-ignore lint/correctness/useExhaustiveDependencies: ask again only when the query or sources change
  useEffect(() => {
    let stale = false;
    const timer = setTimeout(() => {
      const chosen = environment ? { environment } : {};
      call('dataset.check', { id, doc, sql, ...chosen }).then(
        (found) => !stale && setTrouble({ sql, found }),
        () => {},
      );
    }, CHECK_AFTER);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [sql, known, environment]);
  const shown = run?.trouble ? run.trouble : trouble?.sql === sql ? trouble.found : null;
  const asked = run && 'sql' in run.what ? run.what.sql : null;
  const at = shown?.at;
  const message = shown?.message;
  const current = run?.trouble ? asked === sql : true;
  // biome-ignore lint/correctness/useExhaustiveDependencies: a text change means the underline must be recomputed
  useEffect(() => {
    const now = editor.current;
    if (!now) return;
    const found = [];
    if (current && at !== undefined && message) {
      const text = now.state.doc.toString();
      const from = Math.min(offsetOf(text, at), text.length);
      const word = /^[\p{L}\p{N}_]+/u.exec(text.slice(from))?.[0].length ?? 1;
      found.push({
        from,
        to: Math.min(from + word, text.length),
        severity: 'error' as const,
        message,
      });
    }
    now.dispatch(setDiagnostics(now.state, found));
  }, [at, message, current, sql]);

  const format = async () => {
    const made = await attempt(t("Couldn't format it"), () => call('dataset.format', { sql }));
    if (made) write(made.sql);
  };
  const keep = async () => {
    const taken = namesIn(doc);
    const name = await askName(t('Save as new view'), freeViewName(t('New view'), taken), taken);
    if (name) await saveView(id, name, sql, part);
  };

  const saves = useSaveKeys(view ? null : () => void (sql.trim() && keep()), 'Mod+Enter');

  return (
    <div className={styles.pane} {...saves}>
      <Group orientation="vertical">
        <Panel minSize={90} defaultSize="40%">
          <div className={styles.top}>
            <div className={styles.tools}>
              <Button size="sm" variant="primary" icon={Play} shortcut="Mod+Enter" onClick={go}>
                {t('Run')}
              </Button>
              <Button size="sm" icon={Save} disabled={!sql.trim()} onClick={() => void keep()}>
                {t('Save as new view')}
              </Button>
              {view && (
                <Button
                  size="sm"
                  icon={RotateCcw}
                  disabled={savedQuery === undefined || savedQuery === view.query}
                  onClick={() => write(savedQuery ?? '')}
                >
                  {t('Reset')}
                </Button>
              )}
              <Button size="sm" icon={Wand2} disabled={!sql.trim()} onClick={() => void format()}>
                {t('Format')}
              </Button>
            </div>
            <CodeEditor
              key={key}
              ref={editor}
              label={t('SQL query')}
              value={sql}
              place={view && `/views/${doc.views.indexOf(view)}/query`}
              onChange={write}
              language="sql"
              stateKey={`sql ${key}`}
              variables={variables}
              completions={completions}
              extensions={keys}
              placeholder={t('SELECT * FROM source_name')}
              className={styles.editor}
            />
            {wanted > 0 && (
              <div className={styles.params}>
                {values.map((value, at) => (
                  <TextField
                    key={at}
                    label={t('Parameter {number}', { number: at + 1 })}
                    size="sm"
                    mono
                    value={value}
                    onChange={(next) =>
                      setParams(values.map((old, index) => (index === at ? next : old)))
                    }
                    onKeyDown={(event) =>
                      event.key === 'Enter' && !event.nativeEvent.isComposing && go()
                    }
                  />
                ))}
              </div>
            )}
          </div>
        </Panel>
        <Divider label={t('Resize the query and the result')} />
        <Panel minSize={120}>
          {run ? (
            <ResultTable runKey={key} run={run} name={view?.name ?? doc.name} />
          ) : (
            <p className={styles.hint}>{t('Press Run to see the result here.')}</p>
          )}
        </Panel>
      </Group>
    </div>
  );
}
