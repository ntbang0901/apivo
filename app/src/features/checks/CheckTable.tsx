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
  /** `null` ở folder và collection. */
  examples: ExampleDoc[] | null;
  variables: VisibleVariable[];
  /** Kết quả gần nhất, để gợi ý theo dữ liệu thật. */
  report: SendReport | null;
}

/**
 * Những ví dụ mà bảng so tới. Lời nhận xét về dòng không đọc body, mà body có thể nặng nhiều MB và
 * câu hỏi này được gửi sau mỗi phím gõ.
 */
function compared(rows: CheckDoc[], examples: ExampleDoc[]): ExampleDoc[] {
  const names = new Set(rows.filter(({ check }) => check === 'example').map(({ path }) => path));
  return examples
    .filter(({ name }) => names.has(name))
    .map((one) => ({ ...one, request: null, response: { ...one.response, body: '' } }));
}

export function CheckTable({ id, rows, onChange, examples, variables, report }: Props) {
  /** Dòng vừa thêm bằng tay thì nhận con trỏ. */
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
    undoable(t('Đã xóa một dòng kiểm tra'), () =>
      onChange((now) => [...now.slice(0, index), gone, ...now.slice(index)]),
    );
  };
  const replace = (index: number, row: CheckDoc) =>
    onChange((now) => now.map((one, at) => (at === index ? row : one)));
  const rowMenu = (row: CheckDoc, index: number): MenuEntry[] => [
    !isForeign(row) && {
      label: t('Đặt tên cho test…'),
      onSelect: () =>
        void ask({
          title: t('Tên của test'),
          label: t('Tên hiện trong kết quả'),
          initial: row.name || (titles[index] ?? ''),
        }).then((name) => name !== null && replace(index, { ...row, name })),
    },
    row.name !== '' && {
      label: t('Để app tự đặt tên'),
      onSelect: () => replace(index, { ...row, name: '' }),
    },
    { label: t('Nhân đôi dòng'), onSelect: () => add({ ...row }, index) },
    !isForeign(row) && {
      label: t('Đổi dòng này thành script'),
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
        {t('Mã trạng thái {status}', { status })}
      </Button>
      <Button
        size="sm"
        onClick={() => add(blankCheck({ check: 'time', is: 'less', value: '500' }))}
      >
        {t('Dưới 500 ms')}
      </Button>
      <Button size="sm" onClick={() => add(jsonCheck('', 'exists'))}>
        {t('Có trường…')}
      </Button>
      {report?.response && (
        <Button size="sm" icon={Sparkles} onClick={() => void checksFromResponse(id)}>
          {t('Tạo kiểm tra từ response')}
        </Button>
      )}
    </>
  );
  if (!rows.length) {
    return (
      <div ref={table}>
        <EmptyState
          icon={ListChecks}
          title={t('Chưa có kiểm tra nào')}
          actions={
            <>
              <Button
                variant="primary"
                icon={Plus}
                onClick={() => add(blankCheck({ value: status }))}
              >
                {t('Thêm kiểm tra')}
              </Button>
              {templates}
            </>
          }
        >
          {t(
            'Mỗi dòng là một điều phải đúng sau khi nhận response. App, dòng lệnh và Postman đều chạy được, không phải viết JavaScript.',
          )}
        </EmptyState>
      </div>
    );
  }
  return (
    <div ref={table} className={styles.table}>
      <ul className={styles.rows} aria-label={t('Các dòng kiểm tra')}>
        {rows.map((row, index) => (
          <CheckRow
            // Ô nhập lấy chữ từ dòng nên khóa theo vị trí là đủ, và gõ không làm mất con trỏ.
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
          {t('Thêm kiểm tra')}
        </Button>
        {templates}
        <Button size="sm" variant="ghost" icon={Code} onClick={() => void toScript(id)}>
          {t('Đổi thành script…')}
        </Button>
      </div>
    </div>
  );
}

/** Luôn là cùng những hàm đó, mỗi hàm gọi bản mới nhất. */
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

/** Nút vừa bấm mất theo dòng của nó, nên con trỏ sang nút xóa của dòng kế, hết dòng thì tới nút thêm. */
function focusAfterRemoval(table: HTMLElement | null, index: number): void {
  const buttons = [...(table?.querySelectorAll<HTMLElement>('[data-remove]') ?? [])];
  const next = buttons[Math.min(index, buttons.length - 1)];
  (next ?? table?.querySelector<HTMLElement>('button'))?.focus();
}

const NONE: readonly string[] = [];

/** Những chỗ có thật trong response gần nhất, theo từng loại dòng. */
function useOffered(report: SendReport | null): (check: string) => readonly string[] {
  const response = report?.response;
  const id = response ? report.id : null;
  // Body đã bị bỏ khỏi bộ nhớ thì không có gợi ý, gõ tay vẫn được.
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
