import { BookmarkPlus, Download, ListChecks, type LucideIcon } from 'lucide-react';
import { useEffect, useState } from 'react';
import { whileHere } from '@/engine/client';
import { formatNumber, t } from '@/i18n';
import { Parts } from '@/shell/Parts';
import { contributions, findCommand, runCommand } from '@/shell/registry';
import { Safe } from '@/shell/Safe';
import { sendRequest, useSends } from '@/state/send';
import { activeItem } from '@/state/tabs';
import { Button } from '@/ui/Button';
import { ProgressBar } from '@/ui/ProgressBar';
import { toastError } from '@/ui/toast';
import { cancel } from '../request/UrlBar';
import { useCleared } from './clear';
import styles from './NoResponse.module.css';

/** Khung response khi request này chưa có kết quả nào đang hiện. */
export function NoResponse({ id, isSlow }: { id: string; isSlow: boolean }) {
  const places = contributions('responsePlaceholders');
  const shown = places.map(({ useShown }) => useShown(id));
  const isCleared = useCleared((cleared) => id in cleared);
  const isUnknown = !isCleared && shown.includes(null);
  const Instead = isCleared ? null : places.find((_, index) => shown[index])?.component;
  return (
    <>
      <ProgressBar busy={isSlow} at="top" />
      <div className={styles.head} data-response-row="empty">
        <strong>Response</strong>
        <Parts of="responseTools" id={id} side="left" />
      </div>
      <Parts of="responseNotices" id={id} />
      {isSlow ? (
        <Waiting id={id} />
      ) : Instead ? (
        <>
          <div className={styles.also}>
            <Parts of="emptyResponses" id={id} />
          </div>
          <Safe place="responsePlaceholder" of={id}>
            <Instead key={id} id={id} />
          </Safe>
        </>
      ) : (
        !isUnknown && <Suggestions id={id} />
      )}
    </>
  );
}

function Waiting({ id }: { id: string }) {
  const startedAt = useSends((state) => state.sending[id]?.startedAt);
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 100);
    return () => clearInterval(timer);
  }, []);
  const seconds = formatNumber(Math.max(0, now - (startedAt ?? now)) / 1000, 1);
  return (
    <div className={styles.middle}>
      <p role="status">{t('Đã gửi, đang chờ server trả lời…')}</p>
      <p className={styles.clock}>{seconds} s</p>
      <Button size="sm" onClick={() => void cancel(id)}>
        {t('Ngừng gửi')}
      </Button>
    </div>
  );
}

interface Next {
  /** Lệnh chạy trên response vừa nhận. */
  command: string;
  icon: LucideIcon;
  title: () => string;
  /** Lệnh tự gửi rồi mới làm, nên không gửi trước. */
  sends?: boolean;
}

const NEXT: Next[] = [
  {
    command: 'checks.fromResponse',
    icon: ListChecks,
    title: () => t('Gửi + Thêm kiểm tra từ response'),
  },
  { command: 'example.save', icon: BookmarkPlus, title: () => t('Gửi + Lưu làm ví dụ') },
  {
    command: 'request.sendAndSave',
    icon: Download,
    title: () => t('Gửi + Lưu response thành file'),
    sends: true,
  },
];

async function sendThen(id: string, command: string): Promise<void> {
  const isHere = whileHere();
  try {
    const report = await sendRequest(id);
    // Lệnh làm việc với tab đang mở, nên đã sang tab hay workspace khác thì thôi.
    if (report?.response && isHere() && activeItem() === id) runCommand(command);
  } catch (error) {
    toastError(t('Chưa gửi được'), error);
  }
}

function Suggestions({ id }: { id: string }) {
  return (
    <div className={`${styles.middle} ${styles.next}`}>
      <Parts of="emptyResponses" id={id} />
      {NEXT.filter(({ command }) => findCommand(command)).map(({ command, icon, title, sends }) => (
        <Button
          key={command}
          size="sm"
          variant="ghost"
          icon={icon}
          onClick={() => (sends ? runCommand(command) : void sendThen(id, command))}
        >
          {title()}
        </Button>
      ))}
    </div>
  );
}
