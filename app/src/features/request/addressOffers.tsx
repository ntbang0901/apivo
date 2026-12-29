import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { Offer } from '@/editor/Suggestions';
import type { UrlSource, UrlSuggestion } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { spanOf } from '@/search/match';
import { docOf, moveDraft } from '@/state/docs';
import { MethodLabel } from '@/ui/Labels';
import { toast, toastError } from '@/ui/toast';
import styles from './addressOffers.module.css';
import { ago } from './ago';
import { fillAddress, fillEverything, hasOnlyAddress } from './fill';

const MOST = 8;
const FEWEST_LETTERS = 2;
/** Fast typing only searches for what settles. */
const DELAY = 60;

interface Found {
  /** The part used to search, lowercased. */
  wanted: string;
  list: UrlSuggestion[];
}
const NOTHING: Found = { wanted: '', list: [] };

/** Drops `https://`, even when only part of it was typed. */
export function wantedFrom(text: string): string {
  const typed = text.trim().toLowerCase();
  if (['http://', 'https://'].some((scheme) => scheme.startsWith(typed))) return '';
  return typed.replace(/^https?:\/\//, '');
}

/** Used addresses matching what is typed. `ask(null)` drops all suggestions. */
export function useAddressOffers(id: string): {
  offers: Offer[];
  ask: (text: string | null) => void;
} {
  const [found, setFound] = useState(NOTHING);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  /** The answer to an earlier question can arrive after a later one. */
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
          // Without suggestions you can still type and send, so no error is raised mid-typing.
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
    // A new request uses the variables and authorization of the chosen request's place, otherwise
    // `{{variables}}` are empty.
    if (isNew) moveDraft(id, parent);
    toast(isNew ? t('Whole request filled in') : t('Method, URL and params replaced'), {
      kind: 'ok',
      action: { label: t('Undo'), run: undo },
    });
  } catch (error) {
    toastError(t("Couldn't get this request"), error);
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

/** When too narrow the start is cut first, so the match stays visible. */
function Address({ url, wanted }: { url: string; wanted: string }) {
  // Typing the `%C3%A1` form matches the address but it shows as accented letters, so there is nothing to
  // highlight.
  const [at, end] = spanOf(wanted, url) ?? [0, 0];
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
  if (source.type === 'history') return t('History, {time}', { time: ago(source.at) });
  return source.path.slice(0, -1).join(' / ');
}
