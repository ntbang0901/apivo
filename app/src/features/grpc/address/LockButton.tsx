import { Lock, LockOpen } from 'lucide-react';
import type { GrpcAddress } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { editDoc } from '@/state/docs';
import { IconButton } from '@/ui/Button';
import styles from './AddressBar.module.css';

/** App hiểu địa chỉ là TLS hay không, và vì sao. Bấm để ghi hẳn scheme vào địa chỉ. */
export function LockButton({ id, address }: { id: string; address: GrpcAddress | undefined }) {
  const reading = address?.reading;
  if (!reading) return null;
  const why = sentence(reading.reason);
  const variable = address.variable;
  const label = variable
    ? t('{reason}. Địa chỉ lấy từ biến {name}, sửa ở đó.', { reason: why, name: variable })
    : reading.tls
      ? t('{reason}. Bấm để gọi không TLS.', { reason: why })
      : t('{reason}. Bấm để gọi qua TLS.', { reason: why });
  const toggle = () => {
    if (variable) return;
    const scheme = reading.tls ? 'grpc://' : 'grpcs://';
    editDoc<'grpc'>(id, ({ url }) => ({
      url: scheme + url.trim().replace(/^[a-z][\w+.-]*:\/\//i, ''),
    }));
  };
  return (
    <IconButton
      label={label}
      icon={reading.tls ? Lock : LockOpen}
      className={styles.lock}
      data-tls={reading.tls}
      aria-disabled={variable ? true : undefined}
      onClick={toggle}
    />
  );
}
