import { Ban, FileWarning, PlugZap, RotateCw } from 'lucide-react';
import type { Failure, GrpcHint, SendReport } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { contributions } from '@/shell/registry';
import { editDoc } from '@/state/docs';
import { showSection } from '@/state/sections';
import { openSettings } from '@/state/settingsPage';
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
    ...(error ? networkSteps(id, error) : []),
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
            <Button onClick={() => showSection('grpc', id, 'auth')}>{t('Mở Xác thực')}</Button>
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

interface Step {
  label: string;
  run: () => void;
}

/** Sửa tài liệu rồi gọi lại ngay. */
const retryWith = (id: string, change: Parameters<typeof editDoc<'grpc'>>[1]) => () => {
  editDoc<'grpc'>(id, change);
  void startCall(id);
};

/** Lỗi chứng chỉ và proxy sửa giống như với request HTTP. */
function networkSteps(id: string, { kind }: Failure): Step[] {
  const certificates = { label: t('Mở trang Chứng chỉ'), run: () => openSettings('certificates') };
  if (kind === 'proxy') {
    return [{ label: t('Mở cài đặt proxy'), run: () => openSettings('proxy') }];
  }
  if (kind === 'clientCertificate' || kind === 'certificateFile') return [certificates];
  if (kind !== 'certificate') return [];
  const unverified = retryWith(id, ({ settings }) => ({
    settings: { ...settings, verifyTls: false },
  }));
  return [
    { label: t('Bỏ kiểm tra chứng chỉ cho request này rồi gọi lại'), run: unverified },
    certificates,
  ];
}

function hintStep(id: string, hint: GrpcHint): Step {
  const scheme = (next: string) => (url: string) =>
    next + url.trim().replace(/^[a-z][\w+.-]*:\/\//i, '');
  if (hint.kind === 'serverName') {
    return {
      label: t('Kiểm theo tên {name}', { name: hint.name }),
      run: retryWith(id, ({ options }) => ({ options: { ...options, serverName: hint.name } })),
    };
  }
  const isTls = hint.kind === 'useTls';
  return {
    label: isTls ? t('Thử lại với TLS') : t('Thử lại không TLS'),
    run: retryWith(id, ({ url }) => ({ url: scheme(isTls ? 'grpcs://' : 'grpc://')(url) })),
  };
}
