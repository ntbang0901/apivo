import { Ban, FileWarning, PlugZap, RotateCw } from 'lucide-react';
import type { Failure, GrpcHint, SendReport } from '@/engine/api';
import { openProxy } from '@/features/parts/openProxy';
import { sentence, t } from '@/i18n';
import { contributions } from '@/shell/registry';
import { editDoc } from '@/state/docs';
import { showSection } from '@/state/sections';
import { openSettings } from '@/state/settingsPage';
import { Button } from '@/ui/Button';
import { EmptyState } from '@/ui/Notice';
import { withScheme } from '../address';
import { startCall } from '../calls';
import { useDefinitions } from '../definitions';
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
  const variable = useDefinitions((all) => all[id]?.view?.address.variable);
  const hint = report.grpc?.hint;
  // Scheme lấy từ biến thì viết thêm một cái nữa vào đây là hỏng địa chỉ.
  const breaksAddress = variable && (hint?.kind === 'useTls' || hint?.kind === 'usePlain');
  const steps = [
    ...(hint && !breaksAddress ? [hintStep(id, hint)] : []),
    ...offers.flatMap((fix) => fix.steps(id, report)),
    ...(error ? networkSteps(id, error) : []),
  ];
  const needsLogin = error?.kind === 'loginNeeded' || error?.kind === 'token';
  return (
    <EmptyState
      icon={ICONS[state]}
      title={state === 'notSent' ? t('The call could not be made') : t('The call has no result')}
      actions={
        <>
          {steps.map(({ label, run }, index) => (
            <Button key={label} variant={index ? 'default' : 'primary'} onClick={run}>
              {label}
            </Button>
          ))}
          {needsLogin && (
            <Button onClick={() => showSection('grpc', id, 'auth')}>{t('Open Auth')}</Button>
          )}
          <Button icon={RotateCw} onClick={() => void startCall(id)}>
            {t('Invoke again')}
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
  const certificates = { label: t('Open Certificates'), run: () => openSettings('certificates') };
  if (kind === 'proxy') {
    return [{ label: t('Open proxy settings'), run: () => void openProxy(id) }];
  }
  if (kind === 'clientCertificate' || kind === 'certificateFile') return [certificates];
  if (kind !== 'certificate') return [];
  const unverified = retryWith(id, ({ settings }) => ({
    settings: { ...settings, verifyTls: false },
  }));
  return [
    {
      label: t('Turn off certificate verification for this request and call again'),
      run: unverified,
    },
    certificates,
  ];
}

function hintStep(id: string, hint: GrpcHint): Step {
  if (hint.kind === 'definition') {
    return { label: t('Open Definition'), run: () => showSection('grpc', id, 'definition') };
  }
  if (hint.kind === 'serverName') {
    return {
      label: t('Verify as {name}', { name: hint.name }),
      run: retryWith(id, ({ options }) => ({ options: { ...options, serverName: hint.name } })),
    };
  }
  const isTls = hint.kind === 'useTls';
  return {
    label: isTls ? t('Retry with TLS') : t('Retry without TLS'),
    run: retryWith(id, ({ url }) => ({ url: withScheme(url, isTls) })),
  };
}
