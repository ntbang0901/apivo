import { useState } from 'react';
import type { ScanFinding } from '@/engine/api';
import { t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { TextField } from '@/ui/TextField';

export interface VaultTarget {
  kind: 'vault';
  name: string;
  domains: string[];
}

interface VaultProps {
  /** Những gì cần để gợi ý tên. */
  finding: Pick<ScanFinding, 'label' | 'rule' | 'field'>;
  host: string;
  close: (target?: VaultTarget) => void;
}

export function VaultDialog({ finding, host, close }: VaultProps) {
  // Khóa của nhà cung cấp thì gọi theo loại, còn lại gọi theo ô đang chứa nó.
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
  /** Giá trị không còn nằm trong file nào nên không ghi được vào workspace. */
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
