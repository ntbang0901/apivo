import { ChevronsDownUp, ChevronsUpDown, Eraser } from 'lucide-react';
import { type KeyboardEvent, useEffect, useMemo, useState } from 'react';
import { formatNumber, t } from '@/i18n';
import { SidebarFrame } from '@/shell/SidebarFrame';
import { useDocs } from '@/state/docs';
import { onEngine } from '@/state/events';
import { Button, IconButton } from '@/ui/Button';
import { Spinner } from '@/ui/Spinner';
import { Fields } from './Fields';
import { Notes, Nothing } from './Notes';
import { openRow } from './open';
import { PresetResults } from './PresetResults';
import { Results } from './Results';
import { replaceAll, useIsReplacing } from './replace';
import { countChosen, rowsOf } from './rows';
import styles from './SearchView.module.css';
import { askSearch, resetSearch, searchNow, searchSoon, settled, useSearch } from './state';

/** Searches text in every item of the workspace, and replaces in bulk. */
export function SearchView() {
  useFollow();
  const { wanted, result, problem, busy, folded, skipped, next } = useSearch();
  const rows = useMemo(() => rowsOf(result, folded), [result, folded]);
  const [cursor, setCursor] = useState<string | null>(null);
  const at = rows.findIndex(({ key }) => key === cursor);
  const chosen = countChosen(result, skipped);
  const isReplacing = useIsReplacing();

  /** Focus stays in the search box; only the selected row in the list changes. */
  const walk = (event: KeyboardEvent): void => {
    if (event.nativeEvent.isComposing || event.metaKey || event.ctrlKey || event.altKey) return;
    const step = { ArrowDown: 1, ArrowUp: -1, PageDown: 10, PageUp: -10 }[event.key];
    const row = rows[at];
    if (step && rows.length) {
      const to =
        at < 0 && step > 0 ? firstHit() : Math.max(0, Math.min(rows.length - 1, at + step));
      setCursor(rows[to]?.key ?? null);
    } else if (event.key === 'Enter') {
      void (row ? openRow(row, false) : openFirst(setCursor));
    } else return;
    event.preventDefault();
  };
  const firstHit = () =>
    Math.max(
      0,
      rows.findIndex(({ type }) => type === 'hit'),
    );

  const ids = result?.items.map(({ id }) => id) ?? [];
  const isFolded = ids.length > 0 && ids.every((id) => folded[id]);
  const foldAll = () =>
    useSearch.setState({
      folded: isFolded ? {} : Object.fromEntries(ids.map((id) => [id, true as const])),
    });
  return (
    <SidebarFrame
      title={t('Search the workspace')}
      actions={
        <>
          {ids.length > 1 && (
            <IconButton
              label={isFolded ? t('Expand all') : t('Collapse all')}
              icon={isFolded ? ChevronsUpDown : ChevronsDownUp}
              size="sm"
              onClick={foldAll}
            />
          )}
          {wanted.text && (
            <IconButton
              label={t('Search again')}
              icon={Eraser}
              size="sm"
              onClick={() => {
                resetSearch();
                askSearch();
              }}
            />
          )}
        </>
      }
      filter={
        <div className={styles.top}>
          <Fields
            problem={problem}
            onKeyDown={walk}
            current={at >= 0 ? `found-${at}` : undefined}
          />
          {result && result.total > 0 && (
            <div className={styles.summary}>
              <span role="status">
                {t('{count} {count:match|matches} in {items} {items:item|items}', {
                  count: formatNumber(result.total),
                  items: formatNumber(result.totalItems),
                })}
              </span>
              {busy && <Spinner size={12} />}
              {next !== null && (
                <Button
                  size="sm"
                  variant="primary"
                  busy={isReplacing}
                  disabled={!chosen || busy}
                  onClick={() => void replaceAll()}
                >
                  {t('Replace {count} {count:match|matches}', { count: formatNumber(chosen) })}
                </Button>
              )}
            </div>
          )}
        </div>
      }
    >
      <Notes />
      <PresetResults found={result?.presets ?? []} />
      {rows.length > 0 ? (
        <Results rows={rows} cursor={cursor} onCursor={setCursor} onKeyDown={walk} />
      ) : (
        !result?.presets.length && <Nothing />
      )}
    </SidebarFrame>
  );
}

/** Enter right after typing, with no row selected, opens the first match. */
async function openFirst(choose: (key: string) => void): Promise<void> {
  await settled();
  const { result, folded } = useSearch.getState();
  const first = rowsOf(result, folded).find(({ type }) => type === 'hit');
  if (!first) return;
  choose(first.key);
  await openRow(first, false);
}

/** Searches again when files or unsaved edits change, since the user may edit right beside this list. */
function useFollow(): void {
  useEffect(() => {
    if (useSearch.getState().wanted.text) void searchNow();
    const refresh = () => useSearch.getState().wanted.text && searchSoon(EDITING);
    const stops = [onEngine('itemsChanged', refresh), onEngine('resync', refresh)];
    const unsubscribe = useDocs.subscribe(({ docs }, { docs: old }) => {
      const ids = new Set([...Object.keys(docs), ...Object.keys(old)]);
      const isEdited = (id: string) => {
        const [now, before] = [docs[id], old[id]];
        return now?.doc !== before?.doc && Boolean(now?.dirty || before?.dirty || !now?.saved);
      };
      if ([...ids].some(isEdited)) refresh();
    });
    return () => {
      for (const stop of stops) stop();
      unsubscribe();
    };
  }, []);
}

const EDITING = 250;
