import type { EditorView } from '@codemirror/view';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { indentOf } from '@/editor/indent';
import type { ResponseView, SendReport, ViewOf } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { useSends } from '@/state/send';
import { useSettings } from '@/state/settings';
import { Button } from '@/ui/Button';
import { Banner, EmptyState } from '@/ui/Notice';
import { Spinner } from '@/ui/Spinner';
import { Failed } from '../Failed';
import { BodyBar } from './BodyBar';
import styles from './BodySection.module.css';
import { FilterBar } from './filter/FilterBar';
import type { Shape } from './filter/shape';
import { shapeOf } from './filter/shape';
import type { FilterLanguage } from './filter/suggest';
import { parseMarkup } from './filter/xpath';
import { firstMode, isJson, isText, modesFor } from './kinds';
import { BytesView } from './preview/BytesView';
import { Preview } from './preview/Preview';
import {
  changeTools,
  type Expression,
  shownBodies,
  useLook,
  useRecentFilters,
  useTools,
} from './state';
import { TextView, useGoTo } from './text/TextView';
import { type Body, loadBody, MOST_MARKUP, useBody, type Wanted } from './useBody';

export function BodySection({ id }: { id: string }) {
  const report = useSends((state) => state.reports[id]);
  if (!report) return null;
  if (!report.response) return <Failed id={id} report={report} />;
  if (!report.response.size) {
    return (
      <EmptyState title={t('Response không có body')}>
        {t('Server chỉ trả về trạng thái và header.')}
      </EmptyState>
    );
  }
  return <Shown id={id} report={report} response={report.response} />;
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
  const [hasPreview, setHasPreview] = useState(false);
  const pane = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const goTo = useGoTo(view);

  const kind = look.kind ?? detected;
  const isMarkup = kind === 'html' || kind === 'xml';
  const modes = modesFor(kind, hasPreview);
  // Lựa chọn cũ có thể thuộc về loại nội dung khác, còn bảng thì phải đọc xong body mới biết.
  const mode = look.mode && modes.includes(look.mode) ? look.mode : firstMode(kind);
  const language: FilterLanguage = isMarkup
    ? 'xpath'
    : (tools.language ?? guessLanguage(tools.draft));
  const filter =
    tools.filter &&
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
      ...(filter && filter.language !== 'xpath'
        ? { filter: { language: filter.language, text: filter.text } }
        : {}),
    },
    xpath: filter?.language === 'xpath' ? filter.text : null,
  };
  const { body, problem, isLoading } = useBody(wanted);
  useEffect(() => {
    if (body) setDetected(body.info.detected);
  }, [body]);
  useTableCheck(body, setHasPreview);

  const isBytes = mode === 'raw' && (kind === 'msgpack' || !isText(kind));
  const isUnread = body !== null && isText(kind) && !body.text.parts && body.info.problem !== null;
  const showsText = body !== null && mode !== 'preview' && !isBytes && !isUnread;
  const canFilter = isJson(kind) || isMarkup;
  useEffect(() => {
    if (!pane.current) return;
    shownBodies.set(id, { pane: pane.current, canFind: showsText, canFilter });
    return () => void shownBodies.delete(id);
  }, [id, showsText, canFilter]);

  const loadShape = useCallback(() => readShape(base, isMarkup), [base, isMarkup]);
  const applyFilter = (used: Expression) => {
    addRecent(used);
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
        canFilter={canFilter}
        view={view}
      />
      {tools.filterOpen && canFilter && (
        <FilterBar
          isMarkup={isMarkup}
          draft={tools.draft}
          language={language}
          filter={filter}
          results={filterProblem ? null : (body?.results ?? null)}
          problem={filterProblem}
          isLoading={isLoading}
          recent={recent.filter((one) => familyOf(one) === (isMarkup ? 'xpath' : 'json'))}
          loadShape={loadShape}
          calls={tools.calls}
          onDraft={(draft) => changeTools(id, { draft, ...(draft ? {} : { language: null }) })}
          onLanguage={(language) => changeTools(id, { language })}
          onApply={applyFilter}
          onClear={clearFilter}
          onClose={() => {
            changeTools(id, { filterOpen: false, filter: null });
            view.current?.focus();
          }}
        />
      )}
      {response.decodeError && <Banner kind="warn">{response.decodeError}</Banner>}
      {problem && !filter && <Banner kind="error">{problem.message}</Banner>}
      {body && <Notices body={body} isText={showsText} goTo={goTo} />}
      {!body && !problem && (
        <div className={styles.waiting}>{isLoading && <Spinner size={18} />}</div>
      )}
      {body && showsText && <TextView key={body.text.key} id={id} body={body} view={view} />}
      {(isBytes || isUnread) && <BytesView id={report.id} size={response.size} />}
      {body && mode === 'preview' && (
        <Preview view={withoutIndent(body.wanted.view)} info={body.info} />
      )}
    </div>
  );
}

/** JSONPath luôn bắt đầu bằng `$`. */
const guessLanguage = (text: string): FilterLanguage =>
  /^\s*($|\$)/.test(text) ? 'jsonpath' : 'jq';

const familyOf = ({ language }: Expression) => (language === 'xpath' ? 'xpath' : 'json');

const contentTypeOf = ({ headers }: ResponseView) =>
  headers.find(({ name }) => name.toLowerCase() === 'content-type')?.value ?? '';

/** Giá trị trong bảng hiện trên một dòng, nên lấy từ bản chưa thụt vào. */
const withoutIndent = ({ indent: _, ...view }: ViewOf): ViewOf => view;

/** Đọc cả body thành bảng thì tốn, nên chỉ thử khi nó chưa quá lớn. */
const MOST_TABLE = 60 * 1024 * 1024;

/** JSON và SVG chỉ xem trước được khi nội dung cụ thể cho phép. */
function useTableCheck(body: Body | null, onCheck: (hasPreview: boolean) => void): void {
  useEffect(() => {
    if (!body) return;
    const { info, wanted } = body;
    if (!isJson(info.kind)) return onCheck(info.svg);
    if (info.length > MOST_TABLE) return onCheck(false);
    let stale = false;
    call('response.table', {
      view: withoutIndent(wanted.view),
      descending: false,
      filter: '',
      from: 0,
      count: 0,
    }).then(
      (table) => !stale && onCheck(table !== null),
      () => {},
    );
    return () => {
      stale = true;
    };
  }, [body, onCheck]);
}

/** Khóa để gợi ý luôn lấy từ cả body, không phải từ kết quả đang lọc. */
async function readShape(view: ViewOf, isMarkup: boolean): Promise<Shape> {
  if (!isMarkup) return call('response.shape', { view });
  const { info, text } = await loadBody({ view, xpath: null });
  if (info.length > MOST_MARKUP) return {};
  return shapeOf(parseMarkup(await text.whole(), info.kind === 'html'));
}

interface NoticesProps {
  body: Body;
  isText: boolean;
  goTo: (line: number, column: number) => void;
}

function Notices({ body: { info, isPlain, wanted }, isText, goTo }: NoticesProps) {
  const { problem, charset, broken } = info;
  const isAsked = wanted.view.indent !== undefined;
  return (
    <>
      {broken && isText && (
        <Banner kind="warn">
          {t(
            'Có chỗ không đọc được theo bộ mã {charset}. Hãy chọn bộ mã khác ở nút cạnh tên loại nội dung.',
            {
              charset,
            },
          )}
        </Banner>
      )}
      {problem && info.parts === 0 && <Banner kind="warn">{problem.message}</Banner>}
      {problem && isAsked && info.parts > 0 && (
        <Banner
          kind="warn"
          actions={
            <Button size="sm" onClick={() => goTo(problem.line, problem.column)}>
              {t('Tới chỗ đó')}
            </Button>
          }
        >
          {t('Chưa làm đẹp được, đang hiện bản gốc. Dòng {line}, cột {column}: {message}', {
            line: problem.line,
            column: problem.column,
            message: problem.message,
          })}
        </Banner>
      )}
      {isPlain && !problem && isText && (
        <Banner>{t('Body này quá dài để làm đẹp, đang hiện bản gốc.')}</Banner>
      )}
    </>
  );
}
