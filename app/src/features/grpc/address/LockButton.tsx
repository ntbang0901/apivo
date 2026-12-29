import { Lock, LockOpen } from 'lucide-react';
import type { GrpcAddress } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { editDoc } from '@/state/docs';
import { IconButton } from '@/ui/Button';
import { withScheme } from '../address';
import styles from './AddressBar.module.css';

/** Whether the app takes the address as TLS, and why. Click to write the scheme into the address. */
export function LockButton({ id, address }: { id: string; address: GrpcAddress | undefined }) {
  const reading = address?.reading;
  if (!reading) return null;
  const why = sentence(reading.reason);
  const variable = address.variable;
  const label = variable
    ? t('{reason}. The URL comes from variable {name}, change it there.', {
        reason: why,
        name: variable,
      })
    : reading.tls
      ? t('{reason}. Click to call without TLS.', { reason: why })
      : t('{reason}. Click to call over TLS.', { reason: why });
  const toggle = () => {
    if (variable) return;
    editDoc<'grpc'>(id, ({ url }) => ({ url: withScheme(url, !reading.tls) }));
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
