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
  /** Other places also having a variable of this name that the user chose to rename too. */
  others: string[];
}

interface Props {
  scope: string;
  /** The declaring place's name. */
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
      title={t('Rename variable {name}', { name })}
      description={t(
        'Declared in {place}. Everything that uses this variable changes with it, scripts included.',
        {
          place,
        },
      )}
      size="md"
      submitLabel={
        total > 0
          ? t('Rename in {count} {count:place|places}', { count: formatNumber(total) })
          : t('Rename variable')
      }
      submitDisabled={!wanted || !fresh || !uses || taken !== null}
      onClose={() => close()}
      onSubmit={() => close({ to, others })}
    >
      <div className={styles.form}>
        <TextField
          label={t('New name')}
          mono
          selectOnFocus
          value={text}
          onChange={setText}
          error={
            invalid ??
            (taken &&
              t('{places} already has a variable with this name, pick another one', {
                places: taken,
              }))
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
              <p className={styles.note}>{t('Nothing uses this variable yet.')}</p>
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

/** A variable of the same name elsewhere is another variable, so only rename it when chosen. */
function Others({ uses, name, chosen, onChange }: OthersProps) {
  if (!uses.others.length) return null;
  return (
    <Banner kind="warn">
      <p className={styles.line}>
        {t(
          'Other places also declare {name}. Requests reading it from there will use the new name too, so rename it here as well:',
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
      t('{places} already declares {name}. The one with higher priority will hide the other.', {
        places: listed(clashes),
        name: to,
      }),
    unsure.length > 0 &&
      t('Scripts in {names} build variable names at run time. Check them yourself.', {
        names: listed(unsure),
      }),
    unread.length > 0 &&
      t("The files of {names} are broken, so they couldn't be searched.", {
        names: listed(unread),
      }),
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
          {t('{count} of them {count:is a value|are values} kept only on this machine.', {
            count: formatNumber(local),
          })}
        </p>
      )}
    </>
  );
}
