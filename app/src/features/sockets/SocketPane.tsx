import { MessagesSquare } from 'lucide-react';
import { MessageList } from '@/features/parts/messages/MessageList';
import { ResponseHeader } from '@/features/parts/responseHeader/ResponseHeader';
import { t } from '@/i18n';
import type { EditorSection } from '@/shell/registry';
import { Safe } from '@/shell/Safe';
import { useShortcut } from '@/shell/shortcuts';
import { useSection } from '@/state/sections';
import { Kbd } from '@/ui/Kbd';
import { EmptyState } from '@/ui/Notice';
import { Handshake } from './Handshake';
import styles from './SocketPane.module.css';
import { Status } from './Status';
import { useSockets } from './store';

const sectionsOf = (failed: boolean): EditorSection[] => [
  { id: 'messages', order: 10, title: () => t('Messages'), component: Nothing },
  {
    id: 'handshake',
    order: 20,
    title: () => t('Handshake'),
    component: Nothing,
    useMark: () => failed,
    useFailing: () => failed,
  },
];

/** This pane draws each section itself. */
const Nothing = () => null;

/** The lower half of the WebSocket pane: status, sent and received messages, and the handshake. */
export function SocketPane({ id }: { id: string }) {
  const live = useSockets((state) => state.tabs[id]);
  const [section, choose] = useSection('socket', id, 'messages');
  const keys = useShortcut('request.send');
  if (!live) {
    return (
      <EmptyState icon={MessagesSquare} title={t('Sent and received messages appear here')}>
        {keys && (
          <>
            {t('Press Connect, or')} <Kbd keys={keys} />
          </>
        )}
      </EmptyState>
    );
  }
  const current = section === 'handshake' ? 'handshake' : 'messages';
  return (
    <div className={styles.pane}>
      <ResponseHeader
        id={id}
        label={t('Connection sections')}
        sections={sectionsOf(Boolean(live.view.report?.error))}
        current={current}
        onChange={choose}
        wraps
      >
        <Status id={id} live={live} />
      </ResponseHeader>
      <div className={styles.content}>
        <Safe place={`socket:${current}`} of={live.session}>
          {current === 'messages' ? (
            <MessageList log={live.session} />
          ) : (
            <Handshake id={id} live={live} />
          )}
        </Safe>
      </div>
    </div>
  );
}
