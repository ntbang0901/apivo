import { Eye } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { Api, ViewOf } from '@/engine/api';
import { call } from '@/engine/client';
import { httpTone, pillClass } from '@/features/parts/responseHeader/StatusPill';
import { formatNumber, t } from '@/i18n';
import { formatBytes, formatMs } from '@/i18n/units';
import type { EditorSection } from '@/shell/registry';
import { useSection } from '@/state/sections';
import { type Receiving, useSends } from '@/state/send';
import { EmptyState } from '@/ui/Notice';
import { Spinner } from '@/ui/Spinner';
import { PairTable } from '../../parts/PairTable';
import { ResponseHeader } from '../../parts/responseHeader/ResponseHeader';
import bar from '../body/BodyBar.module.css';
import { EventsView } from '../body/preview/EventsView';
import { useLook } from '../body/state';
import { Toggle } from '../body/Toggle';
import styles from './LiveResponse.module.css';
import { LiveText } from './LiveText';

type Incoming = NonNullable<Api['response.incoming']['result']>;

interface Props {
  id: string;
  /** The sections once everything has arrived. */
  sections: EditorSection[];
}

/** The response still arriving. Once done the normal response pane replaces it. */
export function LiveResponse({ id, sections }: Props) {
  const receiving = useSends((state) => state.receiving[id]);
  const head = useHead(receiving);
  // Shared with the normal pane, so finishing stays on the same section.
  const [wanted, choose] = useSection('response', id, 'body');
  const section = wanted === 'headers' ? 'headers' : 'body';
  if (!receiving || !head) return <Spinner size={18} />;
  const { response, waited, textual } = head;
  const isEvents = response.language === 'events';
  return (
    <div className={styles.live}>
      <ResponseHeader
        id={id}
        label={t('Response sections')}
        sections={liveSections(sections, response.headers)}
        current={section}
        onChange={choose}
      >
        <span className={styles.receiving} data-shed="2">
          {receiving.done ? t('Running scripts') : t('Receiving')}
        </span>
        <span className={pillClass(httpTone(response.status))}>
          {response.status}
          {response.reason && <span data-shed="4"> {response.reason}</span>}
        </span>
        <span className={styles.number} title={t('Time until the headers')} data-shed="6">
          {formatMs(waited)}
        </span>
        <span role="status" className={styles.number} data-shed="5">
          {isEvents
            ? t('{count} {count:event|events}', { count: formatNumber(receiving.events) })
            : formatBytes(receiving.bytes)}
        </span>
      </ResponseHeader>
      {section === 'headers' ? (
        <div className={styles.headers}>
          <PairTable pairs={response.headers} />
        </div>
      ) : textual ? (
        <Body id={id} receiving={receiving} isEvents={isEvents} />
      ) : (
        <EmptyState title={t('Receiving {size}', { size: formatBytes(receiving.bytes) })}>
          {t('This kind of content shows once it has arrived in full.')}
        </EmptyState>
      )}
    </div>
  );
}

/**
 * All sections are there, so the row holds still from start to finish. Numbers of the previous send are
 * dropped, keeping only known ones.
 */
function liveSections(sections: EditorSection[], headers: Incoming['response']['headers']) {
  const known: Record<string, number> = {
    body: 0,
    headers: headers.length,
    cookies: headers.filter(({ name }) => /^set-cookie$/i.test(name)).length,
  };
  return sections.map(
    (section): EditorSection => ({
      ...section,
      useMark: () => known[section.id] ?? 0,
      useFailing: undefined,
      notYet: section.id === 'body' || section.id === 'headers' ? undefined : whenDone,
    }),
  );
}

const whenDone = () => t('Available once the response has arrived');

interface BodyProps {
  id: string;
  receiving: Receiving;
  isEvents: boolean;
}

function Body({ id, receiving, isEvents }: BodyProps) {
  const [look, setLook] = useLook(id);
  const [view] = useState<ViewOf>(() => ({
    id: receiving.id,
    contentType: 'text/event-stream',
    jsonFirst: false,
  }));
  if (!isEvents) return <LiveText receiving={receiving} />;
  const mode = look.mode === 'raw' ? 'raw' : 'preview';
  return (
    <>
      <div className={bar.bar}>
        <Toggle
          icon={Eye}
          pressed={mode === 'preview'}
          onClick={() => setLook({ ...look, mode: mode === 'preview' ? 'raw' : 'preview' })}
        >
          {t('Preview')}
        </Toggle>
      </div>
      {mode === 'preview' ? (
        <EventsView view={view} live={receiving.events} />
      ) : (
        <LiveText receiving={receiving} />
      )}
    </>
  );
}

/** Status and headers of the incoming round trip. */
function useHead(receiving: Receiving | undefined): Incoming | null {
  const [head, setHead] = useState<Incoming | null>(null);
  const id = receiving?.id;
  const turn = receiving?.turn;
  // With no declared content type, only the first chunk tells whether it is text.
  const hasBody = Boolean(receiving?.bytes);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `turn` and `hasBody` announce something new
  useEffect(() => {
    if (id === undefined) return;
    let stale = false;
    call('response.incoming', { id }).then(
      (found) => !stale && found && setHead(found),
      // Just finished, so the normal response is about to replace this.
      () => {},
    );
    return () => {
      stale = true;
    };
  }, [id, turn, hasBody]);
  return head;
}
