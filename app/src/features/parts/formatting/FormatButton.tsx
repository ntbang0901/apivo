import { WandSparkles } from 'lucide-react';
import { t } from '@/i18n';
import { useShortcut } from '@/shell/shortcuts';
import { Button } from '@/ui/Button';
import { format } from '.';

/** Làm đẹp khung soạn của phần tử này. */
export function FormatButton({ id, className }: { id: string; className?: string | undefined }) {
  return (
    <Button
      size="sm"
      variant="ghost"
      icon={WandSparkles}
      shortcut={useShortcut('request.format')}
      className={className}
      // Bấm nút không được làm khung soạn mất con trỏ và vùng đang chọn.
      onMouseDown={(event) => event.preventDefault()}
      onClick={() => void format(id)}
    >
      {t('Làm đẹp')}
    </Button>
  );
}
