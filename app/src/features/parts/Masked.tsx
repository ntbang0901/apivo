import { Eye, EyeOff } from 'lucide-react';
import { createContext, type ReactNode, use, useState } from 'react';
import { t } from '@/i18n';
import { IconButton } from '@/ui/Button';

/** Người dùng đã tắt che cho cả khung này. */
export const ShowSecrets = createContext(false);

interface Props<T> {
  value: T;
  /** Bản đã che. `null` khi không có gì phải che. */
  masked: T | null;
  children: (shown: T) => ReactNode;
}

/** Hiện bản đã che, kèm nút xem bản thật, phòng khi đang chia sẻ màn hình. */
export function Masked<T>({ value, masked, children }: Props<T>) {
  const [open, setOpen] = useState(false);
  if (use(ShowSecrets) || masked === null) return children(value);
  return (
    <>
      {children(open ? value : masked)}{' '}
      <IconButton
        label={open ? t('Che giá trị') : t('Hiện giá trị')}
        icon={open ? EyeOff : Eye}
        size="sm"
        onClick={() => setOpen(!open)}
      />
    </>
  );
}
