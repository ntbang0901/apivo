import { Ban, CircleSlash, FileWarning, PlugZap, RotateCw } from 'lucide-react';
import type { SendReport, SendState } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { editDoc, useDoc } from '@/state/docs';
import { showSection } from '@/state/sections';
import { Button } from '@/ui/Button';
import { Badge } from '@/ui/Labels';
import { EmptyState } from '@/ui/Notice';
import { send } from '../request/UrlBar';
import styles from './Failed.module.css';

const ICONS = {
  answered: PlugZap,
  failed: PlugZap,
  notSent: FileWarning,
  skipped: CircleSlash,
  cancelled: Ban,
};

const titles = (): Record<SendState, string> => ({
  answered: '',
  failed: t('Không nhận được response'),
  notSent: t('Request chưa được gửi'),
  skipped: t('Script đã bỏ qua request này'),
  cancelled: t('Đã hủy lần gửi này'),
});

const isCertificateProblem = (code: string) =>
  /^(CERT_|SELF_SIGNED|DEPTH_ZERO|UNABLE_TO|ERR_TLS_CERT|HOSTNAME)/.test(code);

/** Vì sao không có response, và cách sửa ngay tại chỗ. */
export function Failed({ id, report }: { id: string; report: SendReport }) {
  const doc = useDoc<'request'>(id);
  const { error, state } = report;
  const code = error?.code ?? '';
  const retryWithoutCheck = () => {
    if (!doc) return;
    editDoc<'request'>(id, { settings: { ...doc.settings, verifyTls: false } });
    void send(id);
  };
  return (
    <EmptyState
      icon={ICONS[state]}
      title={titles()[state]}
      actions={
        <>
          <Button icon={RotateCw} onClick={() => void send(id)}>
            {t('Gửi lại')}
          </Button>
          {isCertificateProblem(code) && (
            <Button onClick={retryWithoutCheck}>
              {t('Bỏ kiểm tra chứng chỉ cho request này rồi gửi lại')}
            </Button>
          )}
          {/TIMEDOUT/.test(code) && (
            <Button onClick={() => showSection('request', id, 'settings')}>
              {t('Mở cài đặt của request')}
            </Button>
          )}
        </>
      }
    >
      {error && (
        <div className={styles.why}>
          <p className="selectable">{sentence(error.message)}</p>
          {error.hint && <p className={styles.hint}>{sentence(error.hint)}</p>}
          {code && <Badge>{code}</Badge>}
        </div>
      )}
    </EmptyState>
  );
}
