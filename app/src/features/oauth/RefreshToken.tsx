import { RefreshCw } from 'lucide-react';
import { useState } from 'react';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { toast } from '@/ui/toast';
import { keepFocus } from './focus';

/** A button that renews an existing token without anyone signing in. */
export function RefreshToken({ id, onStart }: { id: string; onStart?: () => void }) {
  const [busy, setBusy] = useState(false);
  const refresh = async () => {
    const returnFocus = keepFocus();
    setBusy(true);
    onStart?.();
    const renewed = await attempt(t("Couldn't refresh the token"), () =>
      call('token.refresh', { id }),
    );
    setBusy(false);
    returnFocus();
    if (renewed) toast(t('Token refreshed'), { kind: 'ok' });
  };
  return (
    <Button size="sm" icon={RefreshCw} busy={busy} onClick={() => void refresh()}>
      {t('Refresh')}
    </Button>
  );
}
