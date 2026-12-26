import { ChevronDown, Download, SendHorizontal, Square } from 'lucide-react';
import { useEffect, useState } from 'react';
import { VariableField } from '@/editor/VariableField';
import { call } from '@/engine/client';
import { formatNumber, t } from '@/i18n';
import { platform } from '@/platform';
import { useShortcut } from '@/shell/shortcuts';
import { editDoc, useDoc } from '@/state/docs';
import { useParent } from '@/state/inherited';
import { cancelSend, sendRequest, useSends } from '@/state/send';
import { useVariables } from '@/state/variables';
import { Button } from '@/ui/Button';
import { Menu } from '@/ui/Menu';
import { toast, toastError } from '@/ui/toast';
import { MethodMenu } from './MethodMenu';
import { fileNameFor } from './save';
import styles from './UrlBar.module.css';
import { readUrl, showUrl } from './url';

/** Method, địa chỉ và nút gửi. */
export function UrlBar({ id }: { id: string }) {
  const doc = useDoc<'request'>(id);
  const variables = useVariables(useParent(id));
  const sending = useSends((state) => state.sending[id]);
  if (!doc) return null;
  return (
    <div className={styles.bar}>
      <div className={styles.address}>
        <MethodMenu method={doc.method} onChange={(method) => editDoc<'request'>(id, { method })} />
        <VariableField
          plain
          size="lg"
          label={t('Địa chỉ')}
          placeholder={t('Dán hoặc gõ URL')}
          value={showUrl(doc)}
          onChange={(text) => editDoc<'request'>(id, (now) => readUrl(text, now))}
          variables={variables}
          autoFocus={!doc.url}
          onEnter={() => void send(id)}
          className={styles.url}
        />
        {sending && <div className={styles.progress} />}
      </div>
      {sending ? <Cancel id={id} startedAt={sending.startedAt} /> : <Send id={id} />}
    </div>
  );
}

/** Ô địa chỉ của khung đang dùng. */
export function focusAddress(): void {
  document.querySelector<HTMLElement>(`[data-tabset-active] .${styles.address} textarea`)?.focus();
}

export async function send(id: string): Promise<void> {
  try {
    await sendRequest(id);
  } catch (error) {
    toastError(t('Chưa gửi được'), error);
  }
}

export async function cancel(id: string): Promise<void> {
  try {
    await cancelSend(id);
  } catch (error) {
    toastError(t('Chưa hủy được'), error);
  }
}

async function sendAndSave(id: string): Promise<void> {
  try {
    const report = await sendRequest(id);
    if (!report?.response) return;
    const path = await platform.pickSavePath({
      title: t('Lưu response'),
      name: fileNameFor(report),
    });
    if (!path) return;
    await call('response.save', { id: report.id, path });
    toast(t('Đã lưu response'), { kind: 'ok', description: path });
  } catch (error) {
    toastError(t('Chưa lưu được response'), error);
  }
}

function Send({ id }: { id: string }) {
  const keys = useShortcut('request.send');
  return (
    <div className={styles.send}>
      <Button variant="primary" icon={SendHorizontal} shortcut={keys} onClick={() => void send(id)}>
        {t('Gửi')}
      </Button>
      <Menu
        align="end"
        items={[
          { label: t('Gửi'), icon: SendHorizontal, shortcut: keys, onSelect: () => void send(id) },
          {
            label: t('Gửi rồi lưu response thành file…'),
            icon: Download,
            onSelect: () => void sendAndSave(id),
          },
        ]}
      >
        <Button variant="primary" aria-label={t('Cách gửi khác')} className={styles.more}>
          <ChevronDown size={14} aria-hidden />
        </Button>
      </Menu>
    </div>
  );
}

function Cancel({ id, startedAt }: { id: string; startedAt: number }) {
  const [now, setNow] = useState(startedAt);
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 100);
    return () => clearInterval(timer);
  }, []);
  const seconds = Math.max(0, now - startedAt) / 1000;
  return (
    <Button
      icon={Square}
      shortcut={useShortcut('request.cancel')}
      onClick={() => void cancel(id)}
      className={styles.cancel}
    >
      {t('Hủy')}
      <span className={styles.elapsed}>{formatNumber(seconds, 1)} s</span>
    </Button>
  );
}
