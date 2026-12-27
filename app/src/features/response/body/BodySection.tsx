import type { EditorView } from '@codemirror/view';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { indentOf } from '@/editor/indent';
import type { ResponseView, SendReport, ViewOf } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { useSends } from '@/state/send';
import { useSettings } from '@/state/settings';
import { Banner, EmptyState } from '@/ui/Notice';
import { Skeleton } from '@/ui/Skeleton';
import { Failed } from '../Failed';
import { BodyBar } from './BodyBar';
import bar from './BodyBar.module.css';
import styles from './BodySection.module.css';
import { FilterBar } from './filter/FilterBar';
import type { Shape } from './filter/shape';
import { shapeOf } from './filter/shape';
import { type FilterLanguage, guessLanguage } from './filter/suggest';
import { parseMarkup } from './filter/xpath';
import { firstMode, isEncoded, isJson, isText, modesFor } from './kinds';
import { LoadFailed } from './LoadFailed';
import { Notices } from './Notices';
import { BytesView } from './preview/BytesView';
import { Preview } from './preview/Preview';
import { useTableCheck, withoutIndent } from './preview/useTableCheck';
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
import { loadBody, MOST_MARKUP, useBody, type Wanted } from './useBody';
import { useViewToggles } from './ViewBar';

/** Lớn hơn thế này thì lọc theo từng nhịp gõ làm khựng, nên đợi người dùng bảo. */
const MOST_LIVE = 5 * 1024 * 1024;
/** XPath đọc cả tài liệu trên luồng của giao diện, nên mức thấp hơn. */
const MOST_LIVE_MARKUP = 1024 * 1024;

export function BodySection({ id }: { id: string }) {
  const report = useSends((state) => state.reports[id]);
  if (!report) return null;
  if (!report.response) return <Failed id={id} report={report} />;
  if (!report.response.size) return <Empty id={id} />;
  return <Shown id={id} report={report} response={report.response} />;
}

/** Không có body thì script vẫn có thể đã dựng một trang để xem. */
function Empty({ id }: { id: string }) {
  const views = useViewToggles(id);
  return (
    <>
      {views.length > 0 && (
        <div className={bar.bar} data-response-row="body">
          {views}
        </div>
      )}
      <EmptyState title={t('Response không có body')}>
        {t('Server chỉ trả về trạng thái và header.')}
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
  const [detected, setDetected] = useState(response.language);
  const pane = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const goTo = useGoTo(view);
  const filterInput = useCalled(id, 'filterOpen');

  const kind = look.kind ?? detected;
  const isMarkup = kind === 'html' || kind === 'xml';
  const modes = modesFor(kind, tools.hasPreview === true);
  // Lựa chọn cũ có thể thuộc về loại nội dung khác, còn bảng thì phải đọc xong body mới biết.
  const mode =
    look.mode && (modes.includes(look.mode) || isEncoded(look.mode)) ? look.mode : firstMode(kind);
  const views = useViewToggles(id);
  const language: FilterLanguage = isMarkup
    ? 'xpath'
    : (tools.language ?? guessLanguage(tools.draft));
  const filter =
    tools.filter &&
    !isEncoded(mode) &&
    (isMarkup ? 'xpath' : 'json') === familyOf(tools.filter) &&
    (isMarkup || isJson(kind))
      ? tools.filter
      : null;

  const base: ViewOf = useMemo(
    () => ({
      id: report.id,
      contentType: contentTypeOf(response),
      jsonFirst,
      ...(look.kind ? { kind: look.kind } : {}),
      ...(look.charset ? { charset: look.charset } : {}),
    }),
    [report.id, response, look.kind, look.charset, jsonFirst],
  );
  const wanted: Wanted = {
    view: {
      ...base,
      ...(mode === 'pretty' ? { indent } : {}),
      ...(mode === 'base64' ? { base64: true } : {}),
      ...(filter && filter.language !== 'xpath'
        ? { filter: { language: filter.language, text: filter.text } }
        : {}),
    },
    xpath: filter?.language === 'xpath' ? filter.text : null,
  };
  const { body, problem, isLoading, retry } = useBody(wanted);
  useEffect(() => {
    if (body) setDetected(body.info.detected);
  }, [body]);
  const setHasPreview = useCallback((hasPreview: boolean) => changeTools(id, { hasPreview }), [id]);
  useTableCheck(body, setHasPreview);

  const table = body && withoutIndent(body.wanted.view);
  const isBytes = mode === 'hex' || (mode === 'raw' && (kind === 'msgpack' || !isText(kind)));
  const isUnread = body !== null && isText(kind) && !body.text.parts && body.info.problem !== null;
  const showsText = body !== null && mode !== 'preview' && !isBytes && !isUnread;
  const canFilter = (isJson(kind) || isMarkup) && !isEncoded(mode);
  useEffect(() => {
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
      // Đoán đúng thì cứ để app đoán tiếp khi người dùng viết biểu thức khác.
      language: isMarkup || used.language === guessLanguage(used.text) ? null : used.language,
    });
  };
  const clearFilter = () => changeTools(id, { filter: null });
  const filterProblem = filter ? problem : null;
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
        canFind={showsText}
        canCopy={body !== null && (isText(kind) || mode === 'base64') && !isBytes && !isUnread}
        canFilter={canFilter}
        isFiltering={filter !== null}
        view={view}
        // Nút xem trước đứng trước các nút này. Hiện chúng sớm hơn thì chúng bị đẩy đi ngay dưới chuột.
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
            // Hàng hẹp thì nút lọc đã vào menu ba chấm.
            const funnel = pane.current?.querySelector<HTMLElement>('[data-filter-button]');
            const more = pane.current?.querySelector<HTMLElement>('[data-more]');
            (funnel?.closest('[data-gone]') ? more : funnel)?.focus();
          }}
        />
      )}
      {response.decodeError && <Banner kind="warn">{response.decodeError}</Banner>}
      {problem && !filter && (
        <LoadFailed message={problem.message} isLoading={isLoading} onRetry={retry} />
      )}
      {body && <Notices body={body} isText={showsText} goTo={goTo} />}
      {!body && !problem && (
        <div className={styles.waiting}>{isLoading && <Skeleton shape="lines" />}</div>
      )}
      {body && showsText && <TextView key={body.text.key} id={id} body={body} view={view} />}
      {(isBytes || isUnread) && <BytesView id={report.id} size={response.size} />}
      {body && table && mode === 'preview' && (
        // Lọc hay đổi cách đọc body thì cột xếp và ô đang chọn cũ không còn đúng.
        <Preview key={JSON.stringify(table)} view={table} info={body.info} />
      )}
    </div>
  );
}

const familyOf = ({ language }: Expression) => (language === 'xpath' ? 'xpath' : 'json');

const contentTypeOf = ({ headers }: ResponseView) =>
  headers.find(({ name }) => name.toLowerCase() === 'content-type')?.value ?? '';

/** Khóa để gợi ý luôn lấy từ cả body, không phải từ kết quả đang lọc. */
async function readShape(view: ViewOf, isMarkup: boolean): Promise<Shape> {
  if (!isMarkup) return call('response.shape', { view });
  const { info, text } = await loadBody({ view, xpath: null });
  if (info.length > MOST_MARKUP) return {};
  return shapeOf(parseMarkup(await text.whole(), info.kind === 'html'));
}
