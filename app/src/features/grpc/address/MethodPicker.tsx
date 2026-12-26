import { useVirtualizer } from '@tanstack/react-virtual';
import clsx from 'clsx';
import { ChevronDown, FileCode, RotateCw, TriangleAlert } from 'lucide-react';
import { type KeyboardEvent, useId, useMemo, useRef, useState } from 'react';
import type { GrpcDefinitionView, GrpcMethod } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { formatAgo } from '@/i18n/ago';
import { score } from '@/search/match';
import { editDoc, useDoc } from '@/state/docs';
import { showSection } from '@/state/sections';
import { Button } from '@/ui/Button';
import { Popover } from '@/ui/Popover';
import { Spinner } from '@/ui/Spinner';
import { SearchField } from '@/ui/TextField';
import { methodsOf, readDefinition, useDefinitions } from '../definitions';
import { kindName, shortMethod } from '../kinds';
import { fillSample } from '../message/sample';
import styles from './MethodPicker.module.css';

type Row = { service: string; comment: string } | { method: GrpcMethod; index: number };

const HEIGHT = { service: 26, method: 40 };

/** Method đang chọn, và danh sách method của server hoặc file để chọn. */
export function MethodPicker({ id }: { id: string }) {
  const method = useDoc<'grpc'>(id)?.method ?? '';
  const definition = useDefinitions((all) => all[id]);
  const view = definition?.view;
  const [isOpen, setOpen] = useState(false);
  const known = methodsOf(view).find((one) => one.path === method);
  const isMissing = !!method && !!view?.services.length && !known;
  const open = (next: boolean) => {
    setOpen(next);
    // Mở ra là muốn thấy danh sách mới nhất: file có thể vừa sửa, server có thể vừa bật.
    if (next) void readDefinition(id, { ask: !view?.services.length });
  };
  return (
    <Popover
      title={t('Chọn method')}
      bare
      wide
      align="end"
      open={isOpen}
      onOpenChange={open}
      trigger={
        <button
          type="button"
          className={styles.trigger}
          aria-label={t('Method gRPC: {method}', { method: method || t('chưa chọn') })}
          title={isMissing ? t('Định nghĩa không có method này') : method || undefined}
        >
          {(isMissing || view?.error) && (
            <TriangleAlert size={14} className={styles.warn} aria-hidden />
          )}
          <span className={clsx(styles.name, isMissing && styles.missing, !method && styles.none)}>
            {method ? shortMethod(method) : t('Chọn method')}
          </span>
          {known && <span className={styles.kind}>{kindName(known.kind)}</span>}
          {definition?.loading && <Spinner size={12} />}
          <ChevronDown size={13} aria-hidden />
        </button>
      }
    >
      <Picker
        id={id}
        chosen={method}
        view={view ?? null}
        loading={definition?.loading ?? false}
        failed={definition?.failed ?? null}
        onDone={() => setOpen(false)}
      />
    </Popover>
  );
}

interface Props {
  id: string;
  chosen: string;
  view: GrpcDefinitionView | null;
  loading: boolean;
  failed: string | null;
  onDone: () => void;
}

function Picker({ id, chosen, view, loading, failed, onDone }: Props) {
  const [query, setQuery] = useState('');
  const rows = useMemo(() => rowsOf(view, query), [view, query]);
  const methods = rows.flatMap((row) => ('method' in row ? [row.method] : []));
  const [active, setActive] = useState(() =>
    Math.max(
      0,
      methods.findIndex((one) => one.path === chosen),
    ),
  );
  const box = useRef<HTMLDivElement>(null);
  const listId = useId();
  const list = useVirtualizer({
    count: rows.length,
    getScrollElement: () => box.current,
    estimateSize: (index) => ('method' in (rows[index] as Row) ? HEIGHT.method : HEIGHT.service),
    initialRect: { width: 420, height: 360 },
    overscan: 8,
  });
  const choose = (path: string, method?: GrpcMethod) => {
    editDoc<'grpc'>(id, { method: path });
    onDone();
    if (method) void fillSample(id, method);
  };
  const move = (to: number) => {
    const next = Math.max(0, Math.min(to, methods.length - 1));
    setActive(next);
    list.scrollToIndex(rows.findIndex((row) => 'method' in row && row.index === next));
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    if (event.key === 'ArrowDown') move(active + 1);
    else if (event.key === 'ArrowUp') move(active - 1);
    else if (event.key === 'Enter') {
      const found = methods[active];
      if (found) choose(found.path, found);
      else if (query.trim()) choose(query.trim());
    } else return;
    event.preventDefault();
  };
  return (
    <div className={styles.picker}>
      <SearchField
        label={t('Tìm method')}
        value={query}
        onChange={(text) => {
          setQuery(text);
          setActive(0);
        }}
        onKeyDown={onKeyDown}
        aria-controls={listId}
        aria-activedescendant={methods[active] ? `${listId}-${active}` : undefined}
        autoFocus
        className={styles.search}
      />
      {(view?.error ?? failed) && (
        <p className={clsx(styles.note, styles.error)}>{sentence(view?.error ?? failed ?? '')}</p>
      )}
      {!!view?.problems.length && (
        <p className={clsx(styles.note, styles.error)}>
          {t('Định nghĩa có {count} chỗ hỏng, xem ở mục Định nghĩa.', {
            count: view.problems.length,
          })}
        </p>
      )}
      <div
        ref={box}
        id={listId}
        role="listbox"
        aria-label={t('Các method')}
        className={styles.list}
      >
        <div role="presentation" style={{ height: list.getTotalSize() }} className={styles.space}>
          {list.getVirtualItems().map(({ index, start }) => {
            const row = rows[index] as Row;
            const place = { transform: `translateY(${start}px)` };
            if (!('method' in row)) {
              return (
                <div
                  key={row.service}
                  role="presentation"
                  className={styles.service}
                  style={place}
                  title={row.comment || undefined}
                >
                  {row.service}
                </div>
              );
            }
            const { method } = row;
            return (
              // biome-ignore lint/a11y/useKeyWithClickEvents: phím do ô tìm nhận
              <div
                key={method.path}
                id={`${listId}-${row.index}`}
                role="option"
                tabIndex={-1}
                aria-selected={row.index === active}
                className={clsx(styles.row, method.path === chosen && styles.current)}
                style={place}
                onClick={() => choose(method.path, method)}
                onPointerMove={() => setActive(row.index)}
              >
                <span className={styles.line}>
                  <span className={clsx(styles.method, method.deprecated && styles.old)}>
                    {method.path.split('/').at(-1)}
                  </span>
                  <span className={styles.kind}>{kindName(method.kind)}</span>
                </span>
                <span className={styles.comment}>{method.comment.split('\n')[0]}</span>
              </div>
            );
          })}
        </div>
        {/* Đã có câu nói vì sao chưa có danh sách thì không chỉ thêm cách nữa. */}
        {!methods.length && (loading || !(view?.error ?? failed)) && (
          <Nothing loading={loading} query={query} known={!!view?.services.length} />
        )}
      </div>
      {!view?.services.length && query.trim() && (
        <Button size="sm" variant="ghost" onClick={() => choose(query.trim())}>
          {t('Dùng “{name}” làm tên method', { name: query.trim() })}
        </Button>
      )}
      <footer className={styles.footer}>
        <span className={styles.source}>{sourceOf(view)}</span>
        <Button
          size="sm"
          variant="ghost"
          icon={RotateCw}
          disabled={loading}
          onClick={() => void readDefinition(id, { ask: true, refresh: true })}
        >
          {t('Tải lại')}
        </Button>
        <Button
          size="sm"
          variant="ghost"
          icon={FileCode}
          onClick={() => {
            onDone();
            showSection('grpc', id, 'definition');
          }}
        >
          {t('Chọn file .proto')}
        </Button>
      </footer>
    </div>
  );
}

function Nothing({ loading, query, known }: { loading: boolean; query: string; known: boolean }) {
  if (loading) {
    return (
      <p className={styles.note}>
        <Spinner size={14} /> {t('Đang đọc danh sách method…')}
      </p>
    );
  }
  if (known && query) return <p className={styles.note}>{t('Không có method nào khớp')}</p>;
  return (
    <p className={styles.note}>
      {t('Chưa có danh sách method. Nhập địa chỉ server có bật reflection, hoặc chọn file .proto.')}
    </p>
  );
}

function rowsOf(view: GrpcDefinitionView | null, query: string): Row[] {
  let index = 0;
  return (view?.services ?? []).flatMap((service) => {
    const found = service.methods.filter(
      (method) => !query.trim() || score(query, method.path, method.comment) > 0,
    );
    if (!found.length) return [];
    const rows = found.map((method) => ({ method, index: index++ }));
    return [{ service: service.name, comment: service.comment }, ...rows];
  });
}

/** Danh sách đang lấy từ đâu. */
function sourceOf(view: GrpcDefinitionView | null): string {
  if (!view?.services.length) return '';
  if (view.source === 'files') {
    return view.from ? t('Theo file của {name}', { name: view.from }) : t('Theo file .proto');
  }
  return view.fetchedAt
    ? t('Từ server, {when}', { when: formatAgo(view.fetchedAt) })
    : t('Từ server');
}
