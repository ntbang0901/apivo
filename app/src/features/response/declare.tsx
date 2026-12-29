import { useState } from 'react';
import { t } from '@/i18n';
import { docOf } from '@/state/docs';
import { declareVariable } from '@/state/keepVariable';
import { nodeOf } from '@/state/tree';
import { askForVaultItem, readVault, useVault, vaultItemOf } from '@/state/vault';
import { openVault } from '@/state/vaultPage';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { TextField } from '@/ui/TextField';
import { Checkbox } from '@/ui/Toggle';
import { toast } from '@/ui/toast';
import { attempt } from '../parts/items';
import { nearestScope, scopeName, soundsSecret } from '../parts/secrets';
import { send } from '../request/UrlBar';

/** Asks for a missing variable's value, stores it, then offers to send again. */
export async function declare(id: string, name: string): Promise<void> {
  const inVault = vaultItemOf(name);
  if (inVault !== null) return fillVault(id, inVault);
  const scope = nearestScope(nodeOf(id) ? id : (docOf(id)?.parent ?? null));
  const given = await openDialog<Given>((close) => (
    <DeclareDialog name={name} place={scopeName(scope)} close={close} />
  ));
  if (!given) return;
  const done = await attempt(t("Couldn't set it"), async () => {
    await declareVariable({ scope, name, ...given });
    return true;
  });
  if (!done) return;
  toast(t('{{{name}}} is set', { name }), {
    kind: 'ok',
    action: { label: t('Send again'), run: () => void send(id) },
  });
}

/** An existing item that is empty or disabled is edited in the vault. */
async function fillVault(id: string, name: string): Promise<void> {
  await readVault();
  if (useVault.getState().items?.some((item) => item.name === name)) return openVault(name);
  if (!(await askForVaultItem({ name }))) return;
  toast(t('{{{name}}} is set', { name: `vault:${name}` }), {
    kind: 'ok',
    action: { label: t('Send again'), run: () => void send(id) },
  });
}

interface Given {
  value: string;
  secret: boolean;
}

interface Props {
  name: string;
  place: string;
  close: (given?: Given) => void;
}

function DeclareDialog({ name, place, close }: Props) {
  const [value, setValue] = useState('');
  const [secret, setSecret] = useState(() => soundsSecret(name));
  return (
    <Dialog
      title={t('Set variable {name}', { name })}
      submitLabel={t('Set')}
      submitDisabled={!value.trim()}
      onClose={() => close()}
      onSubmit={() => close({ value: value.trim(), secret })}
    >
      <TextField
        label={t('Value in {scope}', { scope: place })}
        hint={
          secret
            ? t(
                'The value goes to the encrypted store on this machine. Workspace files only get the name.',
              )
            : t('The value stays on this machine and never goes into workspace files.')
        }
        type={secret ? 'password' : 'text'}
        value={value}
        onChange={setValue}
      />
      <Checkbox label={t('Keep secret')} checked={secret} onChange={setSecret} />
    </Dialog>
  );
}
