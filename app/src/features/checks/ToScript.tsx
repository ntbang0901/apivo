import { useState } from 'react';
import type { CheckDoc } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { showScript } from '@/features/parts/scriptPlace';
import { undoable } from '@/features/parts/undo';
import { useLoaded } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { docOf, editDoc } from '@/state/docs';
import { equal } from '@/state/equal';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Checkbox } from '@/ui/Toggle';
import styles from './Checks.module.css';
import { isForeign } from './options';

/** Appends the new code to the end of the script, after a blank line. */
export function append(script: string, code: string): string {
  const before = script.trimEnd();
  return before ? `${before}\n\n${code}\n` : `${code}\n`;
}

/** Removes each moved row once, because a table can have two identical rows. */
function without(rows: CheckDoc[], moved: CheckDoc[]): CheckDoc[] {
  const left = [...rows];
  for (const row of moved) {
    const at = left.findIndex((one) => equal(one, row));
    if (at >= 0) left.splice(at, 1);
  }
  return left;
}

/**
 * Moves the chosen rows into the post-response script. `picked` are their positions in the table; without it
 * the user is asked.
 */
export async function toScript(id: string, picked?: number[]): Promise<void> {
  const isHere = whileHere();
  const doc = docOf(id)?.doc;
  if (!doc || !('checks' in doc)) return;
  const examples = doc.kind === 'request' ? doc.examples : [];
  const chosen =
    picked ??
    (await openDialog<number[]>((close) => (
      <Choose
        rows={doc.checks}
        titlesOf={() => call('check.describe', { rows: doc.checks, examples })}
        close={close}
      />
    )));
  if (!chosen?.length) return;
  const moved = doc.checks.filter((_, index) => chosen.includes(index));
  const code = await attempt(t("Couldn't turn them into a script"), () =>
    call('check.script', { rows: moved.map((row) => ({ ...row, enabled: true })), examples }),
  );
  if (code === null || !isHere()) return;
  const before = docOf(id)?.doc;
  if (!before || !('checks' in before)) return;
  const start = before.scripts.afterResponse.trimEnd();
  const afterResponse = append(before.scripts.afterResponse, code);
  const left = without(before.checks, moved);
  editDoc<'request'>(id, { scripts: { ...before.scripts, afterResponse }, checks: left });
  undoable(t('Turned {count} {count:row|rows} into a script', { count: moved.length }), () =>
    editDoc<'request'>(id, ({ scripts, checks }) => ({
      // The user may have edited the script since, so only the added block is removed.
      scripts: {
        ...scripts,
        afterResponse: scripts.afterResponse.replace(code, () => '').trimEnd(),
      },
      checks: equal(checks, left) ? before.checks : [...checks, ...moved],
    })),
  );
  const line = start ? start.split('\n').length + 2 : 1;
  await showScript(id, { owner: id, phase: 'afterResponse', line });
}

interface ChooseProps {
  rows: CheckDoc[];
  titlesOf: () => Promise<{ title: string }[]>;
  close: (picked?: number[]) => void;
}

function Choose({ rows, titlesOf, close }: ChooseProps) {
  const titles = useLoaded('titles', titlesOf).value;
  const [picked, setPicked] = useState(() =>
    rows.flatMap((row, index) => (row.enabled && !isForeign(row) ? [index] : [])),
  );
  return (
    <Dialog
      title={t('Turn into a script')}
      description={t(
        'The selected rows become pm.test calls in the After response script for you to edit, and leave the table.',
      )}
      submitLabel={t('Turn into a script')}
      submitDisabled={!picked.length}
      onClose={() => close()}
      onSubmit={() => close(picked)}
    >
      <ul className={styles.choices}>
        {rows.map((row, index) =>
          isForeign(row) ? null : (
            <li key={index}>
              <Checkbox
                label={titles?.[index]?.title ?? '…'}
                checked={picked.includes(index)}
                onChange={(on) =>
                  setPicked(on ? [...picked, index] : picked.filter((one) => one !== index))
                }
              />
            </li>
          ),
        )}
      </ul>
    </Dialog>
  );
}
