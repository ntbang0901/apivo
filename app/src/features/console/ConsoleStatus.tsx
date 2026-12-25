import { Terminal } from 'lucide-react';
import { t } from '@/i18n';
import { showArea, useDrawer } from '@/shell/areas';
import { StatusButton } from '@/shell/StatusButton';
import { useShortcut } from '@/shell/shortcuts';
import { isError } from './entries';
import { useConsole } from './state';

/** Nút mở console, kèm số lỗi để biết có chuyện mà không phải mở ra xem. */
export function ConsoleStatus() {
  const [drawer] = useDrawer();
  const errors = useConsole((state) => state.entries.filter(isError).length);
  const open = drawer === 'console';
  return (
    <StatusButton
      icon={Terminal}
      title={open ? t('Đóng console') : t('Mở console')}
      shortcut={useShortcut('view.console')}
      active={open}
      onClick={() => showArea('drawer', open ? null : 'console')}
    >
      Console
      {errors > 0 && <strong>{t('{count} lỗi', { count: errors })}</strong>}
    </StatusButton>
  );
}
