import { ChevronsDownUp, ChevronsUpDown, Eraser } from 'lucide-react';
import { type KeyboardEvent, useEffect, useMemo, useState } from 'react';
import { formatNumber, t } from '@/i18n';
import { SidebarFrame } from '@/shell/SidebarFrame';
import { useDocs } from '@/state/docs';
import { onEngine } from '@/state/events';
import { Button, IconButton } from '@/ui/Button';
import { Banner, EmptyState } from '@/ui/Notice';
import { Spinner } from '@/ui/Spinner';
import { Fields } from './Fields';
import { listed } from './names';
import { openRow } from './open';
import { Results } from './Results';
import { replaceAll, useIsReplacing } from './replace';
import { countChosen, rowsOf } from './rows';
import styles from './SearchView.module.css';
import { askSearch, resetSearch, searchNow, searchSoon, settled, useSearch } from './state';

/** Tìm chữ trong mọi phần tử của workspace, và thay hàng loạt. */
export function SearchView() {
  useFollow();
  const { wanted, result, problem, busy, folded, skipped, next } = useSearch();
  const rows = useMemo(() => rowsOf(result, folded), [result, folded]);
  const [cursor, setCursor] = useState<string | null>(null);
  const at = rows.findIndex(({ key }) => key === cursor);
  const chosen = countChosen(result, skipped);
  const isReplacing = useIsReplacing();

  /** Con trỏ ở lại ô tìm, chỉ dòng đang chọn trong danh sách là đổi. */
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
      title={t('Tìm trong workspace')}
      actions={
        <>
          {ids.length > 1 && (
            <IconButton
              label={isFolded ? t('Mở hết') : t('Thu gọn hết')}
              icon={isFolded ? ChevronsUpDown : ChevronsDownUp}
              size="sm"
              onClick={foldAll}
            />
          )}
          {wanted.text && (
            <IconButton
              label={t('Tìm lại từ đầu')}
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
                {t('{count} chỗ trong {items} phần tử', {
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
                  {t('Thay {count} chỗ', { count: formatNumber(chosen) })}
                </Button>
              )}
            </div>
          )}
        </div>
      }
    >
      <Notes />
      {rows.length > 0 ? (
        <Results rows={rows} cursor={cursor} onCursor={setCursor} onKeyDown={walk} />
      ) : (
        <Nothing />
      )}
    </SidebarFrame>
  );
}

/** Gõ xong rồi Enter ngay, chưa chọn dòng nào, thì mở chỗ khớp đầu tiên. */
async function openFirst(choose: (key: string) => void): Promise<void> {
  await settled();
  const { result, folded } = useSearch.getState();
  const first = rowsOf(result, folded).find(({ type }) => type === 'hit');
  if (!first) return;
  choose(first.key);
  await openRow(first, false);
}

/** Tìm lại khi file hoặc bản đang sửa đổi, vì người dùng có thể sửa ngay cạnh danh sách này. */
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
const MOST_NAMED = 3;

function Notes() {
  const result = useSearch((state) => state.result);
  if (!result) return null;
  const shown = result.items.reduce((sum, { hits }) => sum + hits.length, 0);
  const hidden = result.total - shown;
  const { skipped, unread } = result;
  return (
    <>
      {hidden > 0 && (
        <Banner>
          {t(
            'Đang hiện {shown} chỗ đầu, còn {hidden} chỗ nữa. Gõ rõ hơn hoặc lọc bớt để thấy hết.',
            {
              shown: formatNumber(shown),
              hidden: formatNumber(hidden),
            },
          )}
        </Banner>
      )}
      {skipped.length > 0 && (
        <Banner kind="warn">
          {t(
            'Biểu thức này phải thử quá nhiều cách nên một phần của {names} chưa được tìm. Hãy viết biểu thức đơn giản hơn.',
            { names: listed(skipped, MOST_NAMED) },
          )}
        </Banner>
      )}
      {unread.length > 0 && (
        <Banner kind="warn">
          {t('File của {names} bị hỏng nên chưa được tìm. Mở ra từ cây để xem lỗi.', {
            names: listed(unread, MOST_NAMED),
          })}
        </Banner>
      )}
    </>
  );
}

function Nothing() {
  const { wanted, result, busy, problem } = useSearch();
  if (busy) {
    return (
      <div className={styles.waiting}>
        <Spinner size={16} />
        {t('Đang tìm…')}
      </div>
    );
  }
  if (problem) return null;
  if (!wanted.text) {
    return (
      <p className={styles.hint}>
        {t(
          'Tìm trong tên, địa chỉ, header, body, script, tài liệu, biến và ví dụ. Giá trị của biến bí mật không được tìm, chữ trong ô bí mật không hiện ra.',
        )}
      </p>
    );
  }
  if (!result) return null;
  const isFiltered = Boolean(
    wanted.places.length || wanted.methods.length || wanted.tags.length || wanted.within,
  );
  return (
    <EmptyState title={t('Không tìm thấy gì khớp')}>
      {isFiltered && t('Đang lọc bớt chỗ tìm. Bỏ lọc để tìm trong cả workspace.')}
    </EmptyState>
  );
}
