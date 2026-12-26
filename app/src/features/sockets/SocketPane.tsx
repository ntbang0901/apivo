import { MessagesSquare } from 'lucide-react';
import { MessageList } from '@/features/parts/messages/MessageList';
import { t } from '@/i18n';
import { Safe } from '@/shell/Safe';
import { useShortcut } from '@/shell/shortcuts';
import { useSection } from '@/state/sections';
import { Kbd } from '@/ui/Kbd';
import { EmptyState } from '@/ui/Notice';
import { SectionTabs } from '@/ui/SectionTabs';
import { Handshake } from './Handshake';
import styles from './SocketPane.module.css';
import { Status } from './Status';
import { useSockets } from './store';

/** Nửa dưới của khung WebSocket: trạng thái, tin đi và đến, và lời bắt tay. */
export function SocketPane({ id }: { id: string }) {
  const live = useSockets((state) => state.tabs[id]);
  const [section, choose] = useSection('socket', id, 'messages');
  const keys = useShortcut('request.send');
  if (!live) {
    return (
      <EmptyState icon={MessagesSquare} title={t('Tin gửi và tin nhận sẽ hiện ở đây')}>
        {keys && (
          <>
            {t('Bấm Nối, hoặc')} <Kbd keys={keys} />
          </>
        )}
      </EmptyState>
    );
  }
  const current = section === 'handshake' ? 'handshake' : 'messages';
  return (
    <div className={styles.pane}>
      <Status id={id} live={live} />
      <SectionTabs
        label={t('Các mục của kết nối')}
        value={current}
        sections={[
          { id: 'messages', label: t('Tin nhắn') },
          { id: 'handshake', label: t('Bắt tay'), marked: Boolean(live.view.report?.error) },
        ]}
        onChange={choose}
      />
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
