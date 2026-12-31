import { AskAi } from '@/features/parts/AskAi';
import { debugRequest } from '@/features/parts/agentAsk/actions';
import { t } from '@/i18n';
import { useDoc } from '@/state/docs';
import { useSends } from '@/state/send';

/** Beside the status of a response that is an error. */
export function ResponseAsk({ id }: { id: string }) {
  const status = useSends((state) => state.reports[id]?.response?.status ?? 0);
  // A result shown outside its request, as in a run, has no request of its own to hand over.
  const isRequest = useDoc(id)?.kind === 'request';
  if (!isRequest || status < 400) return null;
  return (
    <AskAi
      sheds
      tooltip={t('Ask an agent why this request failed')}
      onAsk={() => void debugRequest(id)}
    />
  );
}
