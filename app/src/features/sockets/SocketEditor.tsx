import { ItemFrame } from '@/features/parts/frame/ItemFrame';
import { t } from '@/i18n';
import { useDoc } from '@/state/docs';
import { equal } from '@/state/equal';
import { connect, isBusy, useSockets } from './live';
import { SocketBar } from './SocketBar';
import styles from './SocketBar.module.css';
import { SocketPane } from './SocketPane';

/** Khung soạn một kết nối WebSocket, kèm tin của nó. */
export function SocketEditor({ id }: { id: string }) {
  const connecting = useSockets((state) => state.tabs[id]?.view.state === 'connecting');
  return (
    <ItemFrame
      id={id}
      address={
        <>
          <SocketBar id={id} />
          <Stale id={id} />
        </>
      }
      answer={<SocketPane id={id} />}
      busy={connecting}
    />
  );
}

/** Những phần chỉ có tác dụng lúc bắt tay. */
const AT_HANDSHAKE = [
  'url',
  'params',
  'pathParams',
  'headers',
  'auth',
  'settings',
  'connection',
] as const;

/** Đang nối mà đã sửa những gì dùng lúc bắt tay. */
function Stale({ id }: { id: string }) {
  const doc = useDoc<'websocket'>(id);
  const live = useSockets((state) => state.tabs[id]);
  if (!doc || !live || !isBusy(live)) return null;
  if (AT_HANDSHAKE.every((part) => equal(doc[part], live.view.doc[part]))) return null;
  return (
    <div className={styles.stale} role="status">
      <span>{t('Ngắt và nối lại để áp dụng những gì vừa sửa.')}</span>
      <button type="button" className={styles.again} onClick={() => void connect(id)}>
        {t('Nối lại ngay')}
      </button>
    </div>
  );
}
