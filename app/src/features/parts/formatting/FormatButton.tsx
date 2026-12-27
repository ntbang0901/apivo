import type { EditorView } from '@codemirror/view';
import { WandSparkles } from 'lucide-react';
import type { RefObject } from 'react';
import { t } from '@/i18n';
import { useShortcut } from '@/shell/shortcuts';
import { Button } from '@/ui/Button';
import { format } from '.';

interface Props {
  id: string;
  className?: string | undefined;
  disabled?: boolean;
  /** Phần tử có nhiều khung soạn thì nút nằm cạnh khung nào làm đẹp khung đó. */
  view?: RefObject<EditorView | null>;
}

/** Làm đẹp khung soạn của phần tử này. */
export function FormatButton({ id, className, disabled, view }: Props) {
  return (
    <Button
      size="sm"
      variant="ghost"
      icon={WandSparkles}
      shortcut={useShortcut('request.format')}
      className={className}
      disabled={disabled}
      // Bấm nút không được làm khung soạn mất con trỏ và vùng đang chọn.
      onMouseDown={(event) => event.preventDefault()}
      onClick={() => void format(id, view)}
    >
      {t('Làm đẹp')}
    </Button>
  );
}
