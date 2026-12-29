import { useState } from 'react';
import type { ScanFinding } from '@/engine/api';
import { t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { TextField } from '@/ui/TextField';
import { scanList } from './presets';

export interface VaultTarget {
  kind: 'vault';
  name: string;
  domains: string[];
}

interface VaultProps {
  /** What is needed to suggest a name. */
  finding: Pick<ScanFinding, 'label' | 'rule' | 'field'>;
  host: string;
  close: (target?: VaultTarget) => void;
}

export function VaultDialog({ finding, host, close }: VaultProps) {
  // A provider's key is named by its type, others by the field holding them.
  const isProvider = finding.label && finding.rule !== 'custom';
  const [name, setName] = useState(isProvider ? finding.rule : finding.field.toLowerCase());
  const [hosts, setHosts] = useState(host);
  const domains = hosts.split(/[\s,]+/).filter(Boolean);
  return (
    <Dialog
      title={t('Move to the vault')}
      description={t(
        'The vault stays on this machine. Every place holding this value will use {reference} instead.',
        { reference: `{{vault:${name.trim() || t('name')}}}` },
      )}
      submitLabel={t('Move to the vault')}
      submitDisabled={!name.trim()}
      onClose={() => close()}
      onSubmit={() => close({ kind: 'vault', name: name.trim(), domains })}
    >
      <TextField label={t('Name in the vault')} value={name} onChange={setName} selectOnFocus />
      <TextField
        label={t('Hosts allowed to receive this value')}
        hint={t('Separate with commas. Leave empty to allow any host.')}
        value={hosts}
        onChange={setHosts}
        placeholder="api.example.com"
      />
    </Dialog>
  );
}

interface ReasonProps {
  /** The value is no longer in any file, so it cannot be written into the workspace. */
  isGone?: boolean;
  close: (reason?: string) => void;
}

export function ReasonDialog({ isGone, close }: ReasonProps) {
  const [reason, setReason] = useState('');
  return (
    <Dialog
      title={t('Not a secret')}
      description={
        isGone
          ? t(
              'The value is no longer in any file, so only this machine remembers that it is ignored.',
            )
          : t(
              "The reason goes into the workspace's {scanList} file, readable by the whole team. The file holds no values.",
              { scanList: scanList() },
            )
      }
      submitLabel={t('Ignore this value')}
      onClose={() => close()}
      onSubmit={() => close(reason)}
    >
      <TextField label={t('Reason (optional)')} value={reason} onChange={setReason} />
    </Dialog>
  );
}
