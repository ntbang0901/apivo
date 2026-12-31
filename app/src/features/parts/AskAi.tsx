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
}

/** The button that hands what is on screen to an agent. Gone when the user turned these off. */
export function AskAi({ onAsk, tooltip, label, size = 'sm' }: Props) {
  if (!useAiShown()) return null;
  return (
    <Tooltip content={tooltip}>
      <Button size={size} icon={Sparkles} onClick={onAsk}>
        {label ?? t('Ask AI')}
      </Button>
    </Tooltip>
  );
}
