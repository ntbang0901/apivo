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
  /** With several editors on an item, each button formats the editor beside it. */
  view?: RefObject<EditorView | null>;
}

/** Formats this item's editor. */
export function FormatButton({ id, className, disabled, view }: Props) {
  return (
    <Button
      size="sm"
      variant="ghost"
      icon={WandSparkles}
      shortcut={useShortcut('request.format')}
      className={className}
      disabled={disabled}
      // Pressing the button must not take focus or the selection from the editor.
      onMouseDown={(event) => event.preventDefault()}
      onClick={() => void format(id, view)}
    >
      {t('Format')}
    </Button>
  );
}
