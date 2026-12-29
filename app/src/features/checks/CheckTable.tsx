import { Code, ListChecks, Plus, Sparkles } from 'lucide-react';
import { useCallback, useMemo, useRef, useState } from 'react';
import { flushSync } from 'react-dom';
import type { CheckDoc, ExampleDoc, SendReport, VisibleVariable } from '@/engine/api';
import { call } from '@/engine/client';
import { blankCheck, checksFromResponse, jsonCheck } from '@/features/parts/checks';
import { undoable } from '@/features/parts/undo';
import { useLoaded, useRefreshed } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { ask } from '@/ui/dialogs';
import type { MenuEntry } from '@/ui/Menu';
import { EmptyState } from '@/ui/Notice';
import { CheckRow, type RowActions } from './CheckRow';
import styles from './Checks.module.css';
import { isForeign } from './options';
import { useResults, useStopped } from './results';
import { toScript } from './ToScript';

interface Props {
  id: string;
  rows: CheckDoc[];
  onChange: (rows: (now: CheckDoc[]) => CheckDoc[]) => void;
  /** `null` for folders and collections. */
  examples: ExampleDoc[] | null;
  variables: VisibleVariable[];
  /** The latest result, to suggest from real data. */
  report: SendReport | null;
}

/**
 * The examples the table compares with. Row notes do not read the body, which can be many MB and this
 * question is sent after every keystroke.
 */
function compared(rows: CheckDoc[], examples: ExampleDoc[]): ExampleDoc[] {
  const names = new Set(rows.filter(({ check }) => check === 'example').map(({ path }) => path));
  return examples
    .filter(({ name }) => names.has(name))
    .map((one) => ({ ...one, request: null, response: { ...one.response, body: '' } }));
}

export function CheckTable({ id, rows, onChange, examples, variables, report }: Props) {
  /** A row added by hand takes focus. */
  const [added, setAdded] = useState<number | null>(null);
  const table = useRef<HTMLDivElement>(null);
  const names = useMemo(() => examples?.map(({ name }) => name) ?? null, [examples]);
  const known = compared(rows, examples ?? []);
  const described = useRefreshed(JSON.stringify([rows, known]), () =>
    call('check.describe', { rows, examples: known }),
  ).value;
  const titles = (described ?? []).map(({ title }) => title);
  const results = useResults(
    id,
    rows,
    (described ?? []).map(({ key }) => key),
  );
  const isStopped = useStopped(id);
  const offered = useOffered(report);
  const status = String(report?.response?.status ?? 200);
  const add = (row: CheckDoc, after = rows.length - 1) => {
    setAdded(after + 1);
    onChange((now) => [...now.slice(0, after + 1), row, ...now.slice(after + 1)]);
  };
  const remove = (index: number) => {
    const gone = rows[index];
    if (!gone) return;
    setAdded(null);
    flushSync(() => onChange((now) => now.filter((_, at) => at !== index)));
    focusAfterRemoval(table.current, index);
    undoable(t('Deleted a check'), () =>
      onChange((now) => [...now.slice(0, index), gone, ...now.slice(index)]),
    );
  };
  const replace = (index: number, row: CheckDoc) =>
    onChange((now) => now.map((one, at) => (at === index ? row : one)));
  const rowMenu = (row: CheckDoc, index: number): MenuEntry[] => [
    !isForeign(row) && {
      label: t('Name the test…'),
      onSelect: () =>
        void ask({
          title: t('Test name'),
          label: t('Name shown in results'),
          initial: row.name || (titles[index] ?? ''),
        }).then((name) => name !== null && replace(index, { ...row, name })),
    },
    row.name !== '' && {
      label: t('Use the automatic name'),
      onSelect: () => replace(index, { ...row, name: '' }),
    },
    { label: t('Duplicate row'), onSelect: () => add({ ...row }, index) },
    !isForeign(row) && {
      label: t('Turn this row into a script'),
      icon: Code,
      onSelect: () => void toScript(id, [index]),
    },
  ];
  const act = useActions({
    change: replace,
    add: (index) => {
      const row = rows[index];
      if (row) add(blankCheck({ ...row, path: '', name: '' }), index);
    },
    remove,
    menu: (index) => {
      const row = rows[index];
      return row ? rowMenu(row, index) : [];
    },
  });
  const templates = (
    <>
      <Button size="sm" onClick={() => add(blankCheck({ value: status }))}>
        {t('Status code {status}', { status })}
      </Button>
      <Button
        size="sm"
        onClick={() => add(blankCheck({ check: 'time', is: 'less', value: '500' }))}
      >
        {t('Under 500 ms')}
      </Button>
      <Button size="sm" onClick={() => add(jsonCheck('', 'exists'))}>
        {t('Has a field…')}
      </Button>
      {report?.response && (
        <Button size="sm" icon={Sparkles} onClick={() => void checksFromResponse(id)}>
          {t('Create checks from the response')}
        </Button>
      )}
    </>
  );
  if (!rows.length) {
    return (
      <div ref={table}>
        <EmptyState
          icon={ListChecks}
          title={t('No checks yet')}
          actions={
            <>
              <Button
                variant="primary"
                icon={Plus}
                onClick={() => add(blankCheck({ value: status }))}
              >
                {t('Add a check')}
              </Button>
              {templates}
            </>
          }
        >
          {t(
            'Each row is something that must be true once the response arrives. It runs in the app and the CLI, with no JavaScript to write.',
          )}
        </EmptyState>
      </div>
    );
  }
  return (
    <div ref={table} className={styles.table}>
      <ul className={styles.rows} aria-label={t('Checks')}>
        {rows.map((row, index) => (
          <CheckRow
            // The input takes its text from the row, so keying by position is enough and typing keeps focus.
            key={index}
            row={row}
            index={index}
            title={titles[index] ?? ''}
            problem={described?.[index]?.problem ?? null}
            result={results[index]}
            isMissed={isStopped && row.enabled && !results[index]}
            variables={variables}
            offered={offered}
            examples={names}
            status={status}
            autoFocus={added === index}
            act={act}
          />
        ))}
      </ul>
      <div className={styles.tools}>
        <Button size="sm" icon={Plus} onClick={() => add(blankCheck({ value: status }))}>
          {t('Add a check')}
        </Button>
        {templates}
        <Button size="sm" variant="ghost" icon={Code} onClick={() => void toScript(id)}>
          {t('Turn into a script…')}
        </Button>
      </div>
    </div>
  );
}

/** Always the same functions, each calling the latest one. */
function useActions(now: RowActions): RowActions {
  const latest = useRef(now);
  latest.current = now;
  const [act] = useState<RowActions>(() => ({
    change: (index, row) => latest.current.change(index, row),
    add: (index) => latest.current.add(index),
    remove: (index) => latest.current.remove(index),
    menu: (index) => latest.current.menu(index),
  }));
  return act;
}

/**
 * The button just pressed disappears with its row, so focus moves to the next row's delete button, or to the
 * add button after the last.
 */
function focusAfterRemoval(table: HTMLElement | null, index: number): void {
  const buttons = [...(table?.querySelectorAll<HTMLElement>('[data-remove]') ?? [])];
  const next = buttons[Math.min(index, buttons.length - 1)];
  (next ?? table?.querySelector<HTMLElement>('button'))?.focus();
}

const NONE: readonly string[] = [];

/** Places that exist in the latest response, per row kind. */
function useOffered(report: SendReport | null): (check: string) => readonly string[] {
  const response = report?.response;
  const id = response ? report.id : null;
  // A body dropped from memory gives no suggestions; typing by hand still works.
  const paths = useLoaded(id, () => call('check.paths', { id: id as string })).value;
  return useCallback(
    (check: string) => {
      if (check === 'json' || check === 'schema') return paths?.map(({ path }) => path) ?? NONE;
      const headers = response?.headers ?? [];
      if (check === 'header') return [...new Set(headers.map(({ name }) => name))];
      if (check !== 'cookie') return NONE;
      const cookies = headers.filter(({ name }) => name.toLowerCase() === 'set-cookie');
      return [...new Set(cookies.map(({ value }) => value.split('=')[0]?.trim() ?? ''))];
    },
    [paths, response],
  );
}
