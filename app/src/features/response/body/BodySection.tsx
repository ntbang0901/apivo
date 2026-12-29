import type { EditorView } from '@codemirror/view';
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { indentOf } from '@/editor/indent';
import type { ResponseView, SendReport, ViewOf } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { composeOf, useSends } from '@/state/send';
import { useSettings } from '@/state/settings';
import { Banner, EmptyState } from '@/ui/Notice';
import { Skeleton } from '@/ui/Skeleton';
import { send } from '../../request/UrlBar';
import { Failed } from '../Failed';
import { BodyBar } from './BodyBar';
import bar from './BodyBar.module.css';
import styles from './BodySection.module.css';
import { FilterBar } from './filter/FilterBar';
import type { Shape } from './filter/shape';
import { shapeOf } from './filter/shape';
import { guessLanguage } from './filter/suggest';
import { parseMarkup } from './filter/xpath';
import { isEncoded, isJson, isText } from './kinds';
import { LoadFailed } from './LoadFailed';
import { Notices } from './Notices';
import { BytesView } from './preview/BytesView';
import { Preview } from './preview/Preview';
import { useTableCheck, withoutIndent } from './preview/useTableCheck';
import { baseOf, familyOf, kindAhead, readingOf, wantedOf } from './reading';
import {
  changeTools,
  type Expression,
  shownBodies,
  useCalled,
  useLook,
  useRecentFilters,
  useTools,
} from './state';
import { TextView, useGoTo } from './text/TextView';
import { loadBody, MOST_MARKUP, useBody } from './useBody';
import { useViewToggles } from './ViewBar';

/** Larger than this, filtering on every keystroke stalls, so wait until asked. */
const MOST_LIVE = 5 * 1024 * 1024;
/** XPath reads the whole document on the interface thread, so the limit is lower. */
const MOST_LIVE_MARKUP = 1024 * 1024;

export function BodySection({ id }: { id: string }) {
  const report = useSends((state) => state.reports[id]);
  if (!report) return null;
  if (!report.response) return <Failed id={id} report={report} />;
  if (!report.response.size) return <Empty id={id} />;
  return <Shown id={id} report={report} response={report.response} />;
}

/** With no body a script may still have built a page to view. */
function Empty({ id }: { id: string }) {
  const views = useViewToggles(id);
  return (
    <>
      {views.length > 0 && (
        <div className={bar.bar} data-response-row="body">
          {views}
        </div>
      )}
      <EmptyState title={t('The response has no body')}>
        {t('The server returned only a status and headers.')}
      </EmptyState>
    </>
  );
}

interface Props {
  id: string;
  report: SendReport;
  response: ResponseView;
}

function Shown({ id, report, response }: Props) {
  const [look, setLook] = useLook(id);
  const tools = useTools(id);
  const [recent, addRecent] = useRecentFilters(id);
  const indent = useSettings((settings) => indentOf(settings.editor));
  const jsonFirst = useSettings((settings) => settings.response.jsonFirst);
  const [read, setRead] = useState({ report: '', kind: response.language });
  const detected =
    read.report === report.id ? read.kind : (kindAhead(report.id) ?? response.language);
  const pane = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const goTo = useGoTo(view);
  const filterInput = useCalled(id, 'filterOpen');

  const reading = readingOf({ look, tools, detected, hasPreview: tools.hasPreview === true });
  const { kind, isMarkup, modes, mode, language, filter } = reading;
  const views = useViewToggles(id);
  const { kind: chosen, charset } = look;
  const base: ViewOf = useMemo(
    () =>
      baseOf(
        report.id,
        response,
        { ...(chosen ? { kind: chosen } : {}), ...(charset ? { charset } : {}) },
        jsonFirst,
      ),
    [report.id, response, chosen, charset, jsonFirst],
  );
  const { body, problem, isLoading, retry } = useBody(wantedOf(base, reading, indent));
  useEffect(() => {
    if (body) setRead({ report: body.wanted.view.id, kind: body.info.detected });
  }, [body]);
  const setHasPreview = useCallback((hasPreview: boolean) => changeTools(id, { hasPreview }), [id]);
  useTableCheck(body, setHasPreview);

  const table = body && withoutIndent(body.wanted.view);
  const isBytes = mode === 'hex' || (mode === 'raw' && (kind === 'msgpack' || !isText(kind)));
  const isUnread = body !== null && isText(kind) && !body.text.parts && body.info.problem !== null;
  // The buttons hold their places while the body is read, so none of them slides away under the mouse.
  const isReadingText = body === null && !problem && mode !== 'preview' && !isBytes;
  const showsText = body !== null && mode !== 'preview' && !isBytes && !isUnread;
  const canFilter = (isJson(kind) || isMarkup) && !isEncoded(mode);
  // Before drawing, so a shortcut pressed as the response appears does not fall into a gap.
  useLayoutEffect(() => {
    if (!pane.current) return;
    shownBodies.set(id, { pane: pane.current, canFind: showsText, canFilter });
    return () => void shownBodies.delete(id);
  }, [id, showsText, canFilter]);

  const loadShape = useCallback(() => readShape(base, isMarkup), [base, isMarkup]);
  const applyFilter = (used: Expression, isAsked: boolean) => {
    if (isAsked) {
      if (problem) retry();
      addRecent(used);
    }
    const isPage = isMarkup && mode === 'preview';
    if (isPage) setLook({ ...look, mode: 'pretty' });
    changeTools(id, {
      draft: used.text,
      filter: used,
      // If the guess was right, let the app keep guessing when the user writes another expression.
      language: isMarkup || used.language === guessLanguage(used.text) ? null : used.language,
    });
  };
  const clearFilter = () => changeTools(id, { filter: null });
  // A dropped response is not a fault of the filter expression.
  const filterProblem = filter && !problem?.isGone ? problem : null;
  return (
    <div ref={pane} className={styles.body} data-response-body>
      <BodyBar
        id={id}
        report={report}
        response={response}
        body={body}
        kind={kind}
        mode={mode}
        modes={modes}
        look={look}
        onLook={setLook}
        canFind={showsText || isReadingText}
        canCopy={
          (body !== null || !problem) &&
          (isText(kind) || mode === 'base64') &&
          !isBytes &&
          !isUnread
        }
        canFilter={canFilter}
        isFiltering={filter !== null}
        view={view}
        // The preview button comes before these buttons. Showing them earlier would push them away under the
        // mouse.
        views={tools.hasPreview === null && !problem && mode !== 'base64' ? [] : views}
      />
      {tools.filterOpen && canFilter && (
        <FilterBar
          isMarkup={isMarkup}
          isLive={response.size <= (isMarkup ? MOST_LIVE_MARKUP : MOST_LIVE)}
          draft={tools.draft}
          language={language}
          filter={filter}
          results={filterProblem ? null : (body?.results ?? null)}
          problem={filterProblem}
          isLoading={isLoading}
          recent={recent.filter((one) => familyOf(one) === (isMarkup ? 'xpath' : 'json'))}
          loadShape={loadShape}
          input={filterInput}
          onDraft={(draft) => changeTools(id, { draft, ...(draft ? {} : { language: null }) })}
          onLanguage={(language) => changeTools(id, { language })}
          onApply={applyFilter}
          onClear={clearFilter}
          onClose={() => {
            changeTools(id, { filterOpen: false, filter: null });
            // In a narrow row the filter button is in the ellipsis menu.
            const funnel = pane.current?.querySelector<HTMLElement>('[data-filter-button]');
            const more = pane.current?.querySelector<HTMLElement>('[data-more]');
            (funnel?.closest('[data-gone]') ? more : funnel)?.focus();
          }}
        />
      )}
      {response.decodeError && <Banner kind="warn">{response.decodeError}</Banner>}
      {problem && !filterProblem && (
        <LoadFailed
          message={
            problem.isGone ? t('The app removed this content to save memory.') : problem.message
          }
          isLoading={isLoading}
          onRetry={problem.isGone ? undefined : retry}
          // A result of a collection run cannot be sent again on its own.
          onResend={problem.isGone && composeOf(id) ? () => void send(id) : undefined}
        />
      )}
      {body && <Notices body={body} isText={showsText} goTo={goTo} />}
      {!body && !problem && !isBytes && (
        <div className={styles.waiting}>{isLoading && <Skeleton shape="lines" />}</div>
      )}
      {body && showsText && <TextView key={body.text.key} id={id} body={body} view={view} />}
      {(isBytes || isUnread) && <BytesView id={report.id} size={response.size} />}
      {body && table && mode === 'preview' && (
        // After filtering or changing how the body is read, the old sort column and selected cell no longer
        // apply.
        <Preview key={JSON.stringify(table)} view={table} info={body.info} />
      )}
    </div>
  );
}

/** A key so suggestions are always taken from the whole body, not the filtered result. */
async function readShape(view: ViewOf, isMarkup: boolean): Promise<Shape> {
  if (!isMarkup) return call('response.shape', { view });
  const { info, text } = await loadBody({ view, xpath: null });
  if (info.length > MOST_MARKUP) return {};
  return shapeOf(parseMarkup(await text.whole(), info.kind === 'html'));
}
