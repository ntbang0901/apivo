import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { Offer } from '@/editor/Suggestions';
import type { UrlSource, UrlSuggestion } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { docOf, moveDraft } from '@/state/docs';
import { MethodLabel } from '@/ui/Labels';
import { toast, toastError } from '@/ui/toast';
import styles from './addressOffers.module.css';
import { ago } from './ago';
import { fillAddress, fillEverything, hasOnlyAddress } from './fill';

const MOST = 8;
const FEWEST_LETTERS = 2;
/** Gõ nhanh thì chỉ tìm cho những gì đứng lại. */
const DELAY = 60;

interface Found {
  /** Phần đã dùng để tìm, viết thường. */
  wanted: string;
  list: UrlSuggestion[];
}
const NOTHING: Found = { wanted: '', list: [] };

/** Bỏ `https://`, kể cả khi mới gõ một phần của nó. */
export function wantedFrom(text: string): string {
  const typed = text.trim().toLowerCase();
  if (['http://', 'https://'].some((scheme) => scheme.startsWith(typed))) return '';
  return typed.replace(/^https?:\/\//, '');
}

/** Các địa chỉ đã dùng khớp với chữ đang gõ. `ask(null)` là bỏ hết gợi ý. */
export function useAddressOffers(id: string): {
  offers: Offer[];
  ask: (text: string | null) => void;
} {
  const [found, setFound] = useState(NOTHING);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  /** Câu trả lời của lần hỏi cũ có thể tới sau lần hỏi mới. */
  const turn = useRef(0);
  useEffect(() => () => clearTimeout(timer.current), []);

  const ask = useCallback(
    (text: string | null) => {
      const mine = ++turn.current;
      clearTimeout(timer.current);
      const wanted = wantedFrom(text ?? '');
      if (wanted.length < FEWEST_LETTERS) {
        setFound(NOTHING);
        return;
      }
      timer.current = setTimeout(() => {
        call('suggest.urls', { text: wanted, limit: MOST, except: id })
          // Thiếu gợi ý thì vẫn gõ và gửi được, nên không báo lỗi giữa lúc đang gõ.
          .catch(() => [])
          .then((list) => {
            if (mine === turn.current) setFound({ wanted, list });
          });
      }, DELAY);
    },
    [id],
  );

  const offers = useMemo(
    () =>
      found.list.map((one) => ({
        key: `${one.method} ${one.url}`,
        content: <Row {...one} wanted={found.wanted} />,
        run: () => void take(id, one.source),
      })),
    [id, found],
  );
  return { offers, ask };
}

async function take(id: string, source: UrlSource): Promise<void> {
  try {
    const { doc, parent } = await call('suggest.request', { source });
    const now = docOf(id)?.doc;
    if (now?.kind !== 'request') return;
    const isNew = hasOnlyAddress(now);
    const undo = isNew ? fillEverything(id, doc) : fillAddress(id, doc);
    // Request mới dùng luôn biến và xác thực ở chỗ của request được chọn, nếu không thì `{{biến}}` trống.
    if (isNew) moveDraft(id, parent);
    toast(isNew ? t('Đã điền cả request') : t('Đã thay method, địa chỉ và params'), {
      kind: 'ok',
      action: { label: t('Hoàn tác'), run: undo },
    });
  } catch (error) {
    toastError(t('Chưa lấy được request này'), error);
  }
}

function Row({ method, url, source, wanted }: UrlSuggestion & { wanted: string }) {
  return (
    <>
      <MethodLabel method={method} short column />
      <Address url={url} wanted={wanted} />
      <span className={styles.source}>{sourceName(source)}</span>
    </>
  );
}

/** Hẹp quá thì cắt phần đầu trước, để chỗ khớp luôn còn thấy. */
function Address({ url, wanted }: { url: string; wanted: string }) {
  // Gõ dạng `%C3%A1` thì địa chỉ khớp nhưng hiện bằng chữ có dấu, không có gì để tô.
  const found = url.toLowerCase().indexOf(wanted);
  const at = Math.max(0, found);
  const end = found < 0 ? 0 : found + wanted.length;
  return (
    <span className={styles.address} title={url}>
      <span className={styles.head}>{url.slice(0, at)}</span>
      <span className={styles.tail}>
        <mark>{url.slice(at, end)}</mark>
        {url.slice(end)}
      </span>
    </span>
  );
}

function sourceName(source: UrlSource): string {
  if (source.type === 'history') return t('Lịch sử, {time}', { time: ago(source.at) });
  return source.path.slice(0, -1).join(' / ');
}
