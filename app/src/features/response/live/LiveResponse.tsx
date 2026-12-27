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
import { Segmented } from '@/ui/Toggle';
import { ResponseHeader } from '../../parts/responseHeader/ResponseHeader';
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
      <ResponseHeader
        id={id}
        label={t('Các mục của response')}
        sections={liveSections(response.headers.length)}
        current={section}
        onChange={choose}
      >
        <span className={styles.receiving} data-shed="2">
          {receiving.done ? t('Đang chạy script') : t('Đang nhận')}
        </span>
        <span className={pillClass(httpTone(response.status))}>
          {response.status}
          {response.reason && <span data-shed="4"> {response.reason}</span>}
        </span>
        <span className={styles.number} title={t('Chờ tới lúc có header')} data-shed="6">
          {formatMs(waited)}
        </span>
        <span role="status" className={styles.number} data-shed="5">
          {isEvents
            ? t('{count} sự kiện', { count: formatNumber(receiving.events) })
            : formatBytes(receiving.bytes)}
        </span>
      </ResponseHeader>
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

const liveSections = (headers: number): EditorSection[] => [
  { id: 'body', order: 10, title: () => 'Body', component: Nothing },
  {
    id: 'headers',
    order: 30,
    title: () => 'Headers',
    component: Nothing,
    useMark: () => headers,
  },
];

/** Nội dung của response đang về do chính khung này vẽ. */
const Nothing = () => null;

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
