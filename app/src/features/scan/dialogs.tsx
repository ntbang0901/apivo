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
      title={t('Cất vào két')}
      description={t(
        'Két chỉ nằm trên máy này. Mọi chỗ đang viết giá trị này sẽ được thay bằng {reference}.',
        { reference: `{{vault:${name.trim() || t('tên')}}}` },
      )}
      submitLabel={t('Cất vào két')}
      submitDisabled={!name.trim()}
      onClose={() => close()}
      onSubmit={() => close({ kind: 'vault', name: name.trim(), domains })}
    >
      <TextField label={t('Tên trong két')} value={name} onChange={setName} selectOnFocus />
      <TextField
        label={t('Máy được nhận giá trị này')}
        hint={t('Cách nhau bằng dấu phẩy. Để trống là gửi tới máy nào cũng được.')}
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
      title={t('Không phải bí mật')}
      description={
        isGone
          ? t('Giá trị không còn nằm trong file nào, nên chỉ máy này nhớ là đã bỏ qua nó.')
          : t(
              'Lý do được ghi vào file .s1post-scan của workspace, cả nhóm cùng đọc được. File không chứa giá trị.',
            )
      }
      submitLabel={t('Bỏ qua giá trị này')}
      onClose={() => close()}
      onSubmit={() => close(reason)}
    >
      <TextField label={t('Lý do (không bắt buộc)')} value={reason} onChange={setReason} />
    </Dialog>
  );
}
