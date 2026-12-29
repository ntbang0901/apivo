import { KeyRound } from 'lucide-react';
import { useEffect, useState } from 'react';
import { create } from 'zustand';
import type { ScanCommit, ScanFinding } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { announce, move } from '@/features/parts/moveSecrets';
import { t } from '@/i18n';
import type { CommitCheck } from '@/shell/registry';
import { onEngine } from '@/state/events';
import { Button } from '@/ui/Button';
import { namedOr } from '@/ui/ItemName';
import { Banner } from '@/ui/Notice';
import { toast, toastError } from '@/ui/toast';
import { ignore, showSpot } from './actions';
import { isMockCode, kindOfSecret, placeOfSecret } from './describe';
import styles from './Notices.module.css';
import { isInPreset, openPresetWith } from './presets';

/** More than this would push the change list off screen. */
const SHOWN = 3;

interface Commit {
  result: ScanCommit | null;
  /** Places the user has been shown. */
  seen: string;
  /** Increments when the handling level or ignore list changes. */
  changed: number;
}

export const useCommitScan = create<Commit>(() => ({ result: null, seen: '', changed: 0 }));

const signature = (findings: ScanFinding[]): string =>
  findings.map(({ item, pointer, from, masked }) => [item, pointer, from, masked].join()).join('|');

async function look(keys: string[]): Promise<ScanCommit | null> {
  const isHere = whileHere();
  const result = keys.length ? await call('scan.commit', { keys }) : null;
  if (!isHere()) return null;
  useCommitScan.setState({ result });
  return result;
}

/**
 * In block mode there is no commit while secrets remain. In warn mode the user has to see them first: the
 * first press stops, the next goes on. Automatic runs have nobody to look, so they always stop.
 */
async function allows(keys: string[], quiet = false): Promise<boolean> {
  let result: ScanCommit | null;
  try {
    result = await look(keys);
  } catch (error) {
    toastError(t("Couldn't check for secrets before committing"), error);
    return false;
  }
  if (!result?.findings.length) return true;
  const found = signature(result.findings);
  if (result.mode === 'block') {
    toast(t('The items to commit still hold plain-text secrets, so nothing was committed'), {
      kind: 'warn',
    });
    return false;
  }
  if (!quiet && useCommitScan.getState().seen === found) return true;
  if (!quiet) useCommitScan.setState({ seen: found });
  toast(t('Items to commit hold plain-text secrets'), {
    kind: 'warn',
    description: t('See the Git panel. Press Commit again to commit anyway.'),
  });
  return false;
}

function CommitSecrets({ keys, reads }: { keys: string[]; reads: number }) {
  const result = useCommitScan((commit) => commit.result);
  const changed = useCommitScan((commit) => commit.changed);
  const [isWhole, setWhole] = useState(false);
  const picked = keys.join('\n');
  // biome-ignore lint/correctness/useExhaustiveDependencies: `reads` and `changed` say the file changed
  useEffect(() => {
    // A failure will be reported when Commit is pressed.
    void look(picked ? picked.split('\n') : []).catch(() => {});
  }, [picked, reads, changed]);
  const findings = result?.findings ?? [];
  const found = signature(findings);
  useEffect(() => {
    if (found) useCommitScan.setState({ seen: found });
  }, [found]);
  if (!result || !findings.length) return null;
  const shown = isWhole ? findings : findings.slice(0, SHOWN);
  const hidden = findings.length - shown.length;
  // Files that are not items and mock code cannot be fixed by the app.
  const movable = findings.filter((one) => one.pointer !== '' && !isMockCode(one));
  const keep = () =>
    attempt(t("Couldn't store it"), async () => {
      announce([{ moved: await move(movable, { kind: 'variable' }) }]);
    });
  return (
    <Banner kind="warn">
      <strong>
        {result.mode === 'block'
          ? t('Blocked: plain-text secrets remain')
          : t('Items to commit hold plain-text secrets')}
      </strong>
      <ul className={styles.list}>
        {shown.map((one) => (
          <li key={`${one.item} ${one.pointer} ${one.from} ${one.masked}`}>
            {one.pointer ? (
              <button type="button" className={styles.link} onClick={() => void showSpot(one)}>
                {t('{place} in “{name}”', {
                  place: placeOfSecret(one),
                  name: namedOr(result.names[one.item] ?? ''),
                })}
              </button>
            ) : isInPreset(one) ? (
              <button
                type="button"
                className={styles.link}
                onClick={() => void openPresetWith(one.field)}
              >
                {t('{place} in “{name}”', {
                  place: t('Header {name}', { name: one.field }),
                  name: t('Header presets'),
                })}
              </button>
            ) : (
              <div>{result.names[one.item] || one.item}</div>
            )}
            <div>
              {kindOfSecret(one)} <code className={styles.value}>{one.masked}</code>
            </div>
          </li>
        ))}
      </ul>
      {hidden > 0 && (
        <button type="button" className={styles.link} onClick={() => setWhole(true)}>
          {t('{count} more {count:place|places}.', { count: hidden })}
        </button>
      )}
      <div className={styles.actions}>
        {movable.length > 0 && (
          <Button size="sm" variant="primary" icon={KeyRound} onClick={() => void keep()}>
            {t('Move to a secret variable')}
          </Button>
        )}
        {/* This button acts on every place, so all have to be shown first. */}
        {hidden === 0 && (
          <Button size="sm" onClick={() => void ignore(findings)}>
            {t('Not a secret')}
          </Button>
        )}
      </div>
    </Banner>
  );
}

export function watchCommit(): void {
  onEngine('scanChanged', () =>
    useCommitScan.setState(({ changed }) => ({ changed: changed + 1 })),
  );
}

export const commitCheck: CommitCheck = {
  id: 'scan',
  order: 10,
  allows,
  component: CommitSecrets,
};
