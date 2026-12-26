import { useState } from 'react';
import type { VariableUses } from '@/engine/api';
import { formatNumber, t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { Banner } from '@/ui/Notice';
import { TextField } from '@/ui/TextField';
import { Checkbox } from '@/ui/Toggle';
import { scopeName } from '../../parts/secrets';
import { nameProblem } from '../../parts/variableName';
import styles from './RenameDialog.module.css';
import { UseList } from './UseList';
import { useUses } from './useUses';

export interface NewName {
  to: string;
  /** Những nơi khác cũng có biến cùng tên mà người dùng chọn đổi luôn. */
  others: string[];
}

interface Props {
  scope: string;
  /** Tên nơi khai báo. */
  place: string;
  name: string;
  suggested: string;
  close: (chosen?: NewName) => void;
}

export function RenameDialog({ scope, place, name, suggested, close }: Props) {
  const [text, setText] = useState(suggested);
  const [others, setOthers] = useState<string[]>([]);
  const to = text.trim();
  const isNew = to !== '' && to !== name;
  const invalid = nameProblem(to);
  const wanted = isNew && !invalid ? to : undefined;
  const { uses, problem, fresh } = useUses({ scope, name, to: wanted, others });
  const taken = wanted && uses?.taken.length ? uses.taken.join(', ') : null;
  const total = uses?.total ?? 0;
  return (
    <Dialog
      title={t('Đổi tên biến {name}', { name })}
      description={t('Khai báo ở {place}. Mọi nơi dùng biến này đổi theo, kể cả trong script.', {
        place,
      })}
      size="md"
      submitLabel={
        total > 0 ? t('Đổi tên ở {count} chỗ', { count: formatNumber(total) }) : t('Đổi tên biến')
      }
      submitDisabled={!wanted || !fresh || !uses || taken !== null}
      onClose={() => close()}
      onSubmit={() => close({ to, others })}
    >
      <div className={styles.form}>
        <TextField
          label={t('Tên mới')}
          mono
          selectOnFocus
          value={text}
          onChange={setText}
          error={
            invalid ??
            (taken && t('{places} đã có biến tên này, hãy chọn tên khác', { places: taken }))
          }
        />
        {problem && <Banner kind="error">{problem}</Banner>}
        {uses && (
          <>
            <Others uses={uses} name={name} chosen={others} onChange={setOthers} />
            <Warnings uses={uses} to={wanted} />
            {uses.items.length > 0 ? (
              <UseList items={uses.items} name={name} to={wanted} />
            ) : (
              <p className={styles.note}>{t('Chưa có chỗ nào dùng biến này.')}</p>
            )}
          </>
        )}
      </div>
    </Dialog>
  );
}

interface OthersProps {
  uses: VariableUses;
  name: string;
  chosen: string[];
  onChange: (chosen: string[]) => void;
}

/** Biến cùng tên ở nơi khác là một biến khác, nên chỉ đổi khi người dùng chọn. */
function Others({ uses, name, chosen, onChange }: OthersProps) {
  if (!uses.others.length) return null;
  return (
    <Banner kind="warn">
      <p className={styles.line}>
        {t(
          'Nơi khác cũng có biến tên {name}. Request đang lấy giá trị ở đó cũng đổi theo tên mới, nên hãy đổi luôn những nơi này:',
          { name },
        )}
      </p>
      {uses.others.map(({ scope }) => (
        <Checkbox
          key={scope}
          label={scopeName(scope)}
          checked={chosen.includes(scope)}
          onChange={(on) =>
            onChange(on ? [...chosen, scope] : chosen.filter((one) => one !== scope))
          }
        />
      ))}
    </Banner>
  );
}

const MOST_NAMES = 6;
const listed = (names: string[]) =>
  names.length > MOST_NAMES ? `${names.slice(0, MOST_NAMES).join(', ')}…` : names.join(', ');

function Warnings({ uses, to }: { uses: VariableUses; to: string | undefined }) {
  const { clashes, unsure, unread, local } = uses;
  const lines = [
    to &&
      clashes.length > 0 &&
      t('{places} đã có biến tên {name}, nơi được ưu tiên hơn sẽ che nơi còn lại.', {
        places: listed(clashes),
        name: to,
      }),
    unsure.length > 0 &&
      t('Script của {names} gọi biến bằng tên chỉ biết lúc chạy, hãy tự xem lại.', {
        names: listed(unsure),
      }),
    unread.length > 0 &&
      t('File của {names} đang hỏng nên không tìm được trong đó.', { names: listed(unread) }),
  ].filter((line) => typeof line === 'string' && line !== '');
  return (
    <>
      {lines.length > 0 && (
        <Banner kind="warn">
          {lines.map((line) => (
            <p key={String(line)} className={styles.line}>
              {line}
            </p>
          ))}
        </Banner>
      )}
      {local > 0 && (
        <p className={styles.note}>
          {t('Trong đó có {count} giá trị riêng của máy này.', { count: formatNumber(local) })}
        </p>
      )}
    </>
  );
}
