import { Sparkles } from 'lucide-react';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Tooltip } from '@/ui/Tooltip';
import { useAiShown } from './agentState';

interface Props {
  onAsk: () => void;
  /** What will be asked, shown on hover. */
  tooltip: string;
  label?: string;
  size?: 'sm' | 'md';
  /** On a row that drops what does not fit: first the words go, then the button. */
  sheds?: boolean;
}

/** The button that hands what is on screen to an agent. Gone when the user turned these off. */
export function AskAi({ onAsk, tooltip, label = t('Ask AI'), size = 'sm', sheds }: Props) {
  if (!useAiShown()) return null;
  return (
    <Tooltip content={tooltip}>
      <Button
        size={size}
        icon={Sparkles}
        onClick={onAsk}
        aria-label={label}
        data-shed={sheds ? '8' : undefined}
      >
        <span data-shed={sheds ? '1' : undefined}>{label}</span>
      </Button>
    </Tooltip>
  );
}
