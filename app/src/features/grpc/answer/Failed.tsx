import { Ban, FileWarning, PlugZap, RotateCw } from 'lucide-react';
import type { GrpcHint, SendReport } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { contributions } from '@/shell/registry';
import { editDoc } from '@/state/docs';
import { showSection } from '@/state/sections';
import { Button } from '@/ui/Button';
import { EmptyState } from '@/ui/Notice';
import { startCall } from '../calls';
import styles from './Answer.module.css';

const ICONS = {
  answered: PlugZap,
  failed: PlugZap,
  notSent: FileWarning,
  skipped: Ban,
  cancelled: Ban,
};

/** Vì sao lời gọi không có kết quả, và cách sửa ngay tại chỗ. */
export function Failed({ id, report }: { id: string; report: SendReport }) {
  const { error, state } = report;
  // Lời mời đăng nhập của HTTP không chạy được cho gRPC, nên mở mục Xác thực thay vào.
  const offers = contributions('sendFixes').filter((fix) => fix.id !== 'token');
  const steps = [
    ...(report.grpc?.hint ? [hintStep(id, report.grpc.hint)] : []),
    ...offers.flatMap((fix) => fix.steps(id, report)),
  ];
  const needsLogin = error?.kind === 'loginNeeded' || error?.kind === 'token';
  return (
    <EmptyState
      icon={ICONS[state]}
      title={state === 'notSent' ? t('Chưa gọi được') : t('Lời gọi không có kết quả')}
      actions={
        <>
          {steps.map(({ label, run }, index) => (
            <Button key={label} variant={index ? 'default' : 'primary'} onClick={run}>
              {label}
            </Button>
          ))}
          {needsLogin && (
            <Button onClick={() => showSection('request', id, 'auth')}>{t('Mở Xác thực')}</Button>
          )}
          <Button icon={RotateCw} onClick={() => void startCall(id)}>
            {t('Gọi lại')}
          </Button>
        </>
      }
    >
      {error && (
        <div className={styles.why}>
          <p className="selectable">{sentence(error.message)}</p>
          {error.hint && <p>{sentence(error.hint)}</p>}
        </div>
      )}
    </EmptyState>
  );
}

function hintStep(id: string, hint: GrpcHint): { label: string; run: () => void } {
  const scheme = (next: string) => (url: string) =>
    next + url.trim().replace(/^[a-z][\w+.-]*:\/\//i, '');
  const apply = (change: Parameters<typeof editDoc<'grpc'>>[1]) => () => {
    editDoc<'grpc'>(id, change);
    void startCall(id);
  };
  if (hint.kind === 'serverName') {
    return {
      label: t('Kiểm theo tên {name}', { name: hint.name }),
      run: apply(({ options }) => ({ options: { ...options, serverName: hint.name } })),
    };
  }
  const isTls = hint.kind === 'useTls';
  return {
    label: isTls ? t('Thử lại với TLS') : t('Thử lại không TLS'),
    run: apply(({ url }) => ({ url: scheme(isTls ? 'grpcs://' : 'grpc://')(url) })),
  };
}
