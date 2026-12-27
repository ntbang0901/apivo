import { useEffect, useState } from 'react';
import type { Api, ViewOf } from '@/engine/api';
import { call } from '@/engine/client';
import { formatNumber, t } from '@/i18n';
import { formatBytes, formatMs } from '@/i18n/units';
import { useSection } from '@/state/sections';
import { type Receiving, useSends } from '@/state/send';
import { StatusBadge } from '@/ui/Labels';
import { EmptyState } from '@/ui/Notice';
import { SectionTabs } from '@/ui/SectionTabs';
import { Spinner } from '@/ui/Spinner';
import { Segmented } from '@/ui/Toggle';
import { modeName, modesFor } from '../body/kinds';
import { EventsView } from '../body/preview/EventsView';
import { useLook } from '../body/state';
import styles from './LiveResponse.module.css';
import { LiveText } from './LiveText';

type Incoming = NonNullable<Api['response.incoming']['result']>;

/** Response đang về. Nhận xong thì khung response thường hiện thay. */
export function LiveResponse({ id }: { id: string }) {
  const receiving = useSends((state) => state.receiving[id]);
  const head = useHead(receiving);
  // Chung với khung response thường, để nhận xong vẫn ở đúng mục đang xem.
  const [wanted, choose] = useSection('response', id, 'body');
  const section = wanted === 'headers' ? 'headers' : 'body';
  if (!receiving || !head) return <Spinner size={18} />;
  const { response, waited, textual } = head;
  const isEvents = response.language === 'events';
  return (
    <div className={styles.live}>
      <SectionTabs
        label={t('Các mục của response')}
        sections={[
          { id: 'body', label: 'Body' },
          { id: 'headers', label: 'Headers', count: response.headers.length },
        ]}
        value={section}
        onChange={choose}
        trailing={
          <div className={styles.summary}>
            <span className={styles.receiving}>
              {receiving.done ? t('Đang chạy script') : t('Đang nhận')}
            </span>
            <StatusBadge status={response.status} reason={response.reason} />
            <span title={t('Chờ tới lúc có header')}>{formatMs(waited)}</span>
            <span role="status">
              {isEvents
                ? t('{count} sự kiện', { count: formatNumber(receiving.events) })
                : formatBytes(receiving.bytes)}
            </span>
          </div>
        }
      />
      {section === 'headers' ? (
        <dl className={styles.headers}>
          {response.headers.map(({ name, value, secret }, index) => (
            <div key={index}>
              <dt>{name}</dt>
              <dd>{secret ? '••••••' : value}</dd>
            </div>
          ))}
        </dl>
      ) : textual ? (
        <Body id={id} receiving={receiving} isEvents={isEvents} />
      ) : (
        <EmptyState title={t('Đang nhận {size}', { size: formatBytes(receiving.bytes) })}>
          {t('Nội dung loại này hiện khi đã nhận xong.')}
        </EmptyState>
      )}
    </div>
  );
}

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
      <div className={styles.modes}>
        <Segmented
          size="sm"
          label={t('Cách xem body')}
          value={mode}
          options={modesFor('events').map((value) => ({ value, label: modeName(value, 'events') }))}
          onChange={(mode) => setLook({ ...look, mode })}
        />
      </div>
      {mode === 'preview' ? (
        <EventsView view={view} live={receiving.events} />
      ) : (
        <LiveText receiving={receiving} />
      )}
    </>
  );
}

/** Trạng thái và header của lượt đang về. */
function useHead(receiving: Receiving | undefined): Incoming | null {
  const [head, setHead] = useState<Incoming | null>(null);
  const id = receiving?.id;
  const turn = receiving?.turn;
  // Server không khai loại nội dung thì tới đoạn đầu tiên mới đoán được đó là chữ hay không.
  const hasBody = Boolean(receiving?.bytes);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `turn` và `hasBody` báo là có gì mới
  useEffect(() => {
    if (id === undefined) return;
    let stale = false;
    call('response.incoming', { id }).then(
      (found) => !stale && found && setHead(found),
      // Vừa nhận xong thì response thường sắp hiện ra thay.
      () => {},
    );
    return () => {
      stale = true;
    };
  }, [id, turn, hasBody]);
  return head;
}
