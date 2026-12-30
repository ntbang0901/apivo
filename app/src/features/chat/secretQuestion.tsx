import { call } from '@/engine/client';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { toastError } from '@/ui/toast';

type Sent = 'name' | 'written' | null;

/** Before a known secret goes to a model, the user says how it goes. `null` when not at all. */
export async function howToSend(text: string): Promise<Sent> {
  let names: string[];
  try {
    names = (await call('chat.check', { text })) ?? [];
  } catch (error) {
    // Not knowing is no reason to let a secret out.
    toastError(t("Couldn't send the message"), error);
    return null;
  }
  if (!names.length) return 'written';
  const answer = await openDialog<Sent>((close) => (
    <Dialog
      title={t('This looks like the value of {name}', { name: names.join(', ') })}
      onClose={() => close(null)}
      onSubmit={() => close('name')}
      submitLabel={t('Send the variable name')}
      extra={<Button onClick={() => close('written')}>{t('Send as written')}</Button>}
    >
      <p>
        {t(
          'The agent does not need the value: it reads variables through the app, which hides secrets.',
        )}
      </p>
    </Dialog>
  ));
  return answer ?? null;
}
