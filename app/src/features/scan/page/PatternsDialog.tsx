import { Pencil, Trash2 } from 'lucide-react';
import { type ReactNode, useEffect, useState } from 'react';
import type { CustomPattern, PatternTrial, ScanWorkspace } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { Button, IconButton } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { TextField } from '@/ui/TextField';
import { Checkbox } from '@/ui/Toggle';
import styles from './PatternsDialog.module.css';

const BLANK: CustomPattern = { id: '', name: '', regex: '', enabled: true };

/** Highlights matching stretches in text the user pasted. */
function marked(sample: string, matches: PatternTrial['matches']): ReactNode[] {
  const parts: ReactNode[] = [];
  let at = 0;
  for (const { from, to } of matches) {
    parts.push(sample.slice(at, from), <mark key={from}>{sample.slice(from, to)}</mark>);
    at = to;
  }
  parts.push(sample.slice(at));
  return parts;
}

interface Tried {
  sample: string;
  trial: PatternTrial;
}

export function PatternsDialog({
  workspaces,
  close,
}: {
  workspaces: ScanWorkspace[];
  close: () => void;
}) {
  const [patterns, setPatterns] = useState<CustomPattern[] | null>(null);
  const [draft, setDraft] = useState(BLANK);
  const [sample, setSample] = useState('');
  const [roots, setRoots] = useState<ReadonlySet<string>>(new Set());
  const [tried, setTried] = useState<Tried | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [kinds, setKinds] = useState<string[]>([]);

  const run = async (work: () => Promise<void>) => {
    setBusy(true);
    setProblem(null);
    try {
      await work();
    } catch (error) {
      setProblem(errorMessage(error));
    } finally {
      setBusy(false);
    }
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: only read when the dialog opens
  useEffect(() => {
    void run(async () => {
      setPatterns(await call('scan.patterns'));
      setKinds(await call('scan.kinds'));
    });
  }, []);

  const change = (part: Partial<CustomPattern>) => {
    setDraft((now) => ({ ...now, ...part }));
    setTried(null);
    setProblem(null);
  };
  const isReady = Boolean(draft.name.trim() && draft.regex);
  const save = () =>
    run(async () => {
      setPatterns(await call('scan.savePattern', { pattern: draft }));
      change(BLANK);
    });
  const tryIt = () =>
    run(async () => {
      const trial = await call('scan.tryPattern', {
        pattern: draft,
        sample,
        roots: [...roots],
      });
      setTried({ sample, trial });
    });
  const toggle = (pattern: CustomPattern, enabled: boolean) =>
    run(async () => {
      setPatterns(await call('scan.savePattern', { pattern: { ...pattern, enabled } }));
    });
  const remove = (id: string) =>
    run(async () => {
      setPatterns(await call('scan.removePattern', { id }));
      if (draft.id === id) change(BLANK);
    });
  const pick = (root: string, on: boolean) => {
    const next = new Set(roots);
    if (on) next.add(root);
    else next.delete(root);
    setRoots(next);
    setTried(null);
  };

  return (
    <Dialog
      title={t('Custom patterns')}
      description={t(
        "For keys the app doesn't know, such as your company's own tokens. Used for every workspace on this machine.",
      )}
      size="lg"
      submitLabel={draft.id ? t('Save changes') : t('Add pattern')}
      submitDisabled={!isReady}
      busy={busy}
      onClose={close}
      onSubmit={() => void save()}
    >
      {kinds.length > 0 && (
        <details className={styles.kinds}>
          <summary>
            {t('The app already knows {count} kinds of keys', { count: kinds.length })}
          </summary>
          <ul>
            {kinds.map((kind) => (
              <li key={kind}>{kind}</li>
            ))}
          </ul>
          <p>
            {t(
              'Plus private keys, JWTs, connection strings, passwords in addresses and text typed into sensitive fields.',
            )}
          </p>
        </details>
      )}
      {patterns && patterns.length > 0 && (
        <ul className={styles.patterns}>
          {patterns.map((pattern) => (
            <li key={pattern.id}>
              <Checkbox
                label={t('Enable pattern {name}', { name: pattern.name })}
                hideLabel
                checked={pattern.enabled}
                onChange={(on) => void toggle(pattern, on)}
              />
              <span className={styles.name}>{pattern.name}</span>
              <code className={styles.regex}>{pattern.regex}</code>
              <IconButton
                label={t('Edit pattern {name}', { name: pattern.name })}
                icon={Pencil}
                size="sm"
                onClick={() => change(pattern)}
              />
              <IconButton
                label={t('Delete pattern {name}', { name: pattern.name })}
                icon={Trash2}
                size="sm"
                onClick={() => void remove(pattern.id)}
              />
            </li>
          ))}
        </ul>
      )}
      <TextField
        label={t('Pattern name')}
        value={draft.name}
        onChange={(name) => change({ name })}
        data-first-focus
      />
      <TextField
        label={t('Regular expression')}
        hint={t('With parentheses, the first group is the secret part.')}
        value={draft.regex}
        onChange={(regex) => change({ regex })}
        placeholder="ACME-[0-9a-f]{32}"
        mono
      />
      <label className={styles.sample}>
        <span>{t('Sample text')}</span>
        <textarea
          rows={3}
          spellCheck={false}
          value={sample}
          onChange={(event) => {
            setSample(event.target.value);
            setTried(null);
          }}
        />
      </label>
      {workspaces.length > 0 && (
        <fieldset className={styles.on}>
          <legend>{t('Try on workspaces')}</legend>
          {workspaces.map(({ id, root, name }) => (
            <Checkbox
              key={id}
              label={name}
              checked={roots.has(root)}
              onChange={(on) => pick(root, on)}
            />
          ))}
        </fieldset>
      )}
      <div>
        <Button
          size="sm"
          disabled={!isReady || (!sample && !roots.size)}
          busy={busy}
          onClick={() => void tryIt()}
        >
          {t('Try pattern')}
        </Button>
      </div>
      {tried && <Result {...tried} />}
      {problem && (
        <p className={styles.problem} role="alert">
          {problem}
        </p>
      )}
    </Dialog>
  );
}

function Result({ sample, trial }: Tried) {
  return (
    <div className={styles.result} role="status">
      {sample && (
        <div>
          <div>
            {trial.matches.length
              ? t('{count} {count:match|matches} in the text', { count: trial.matches.length })
              : t('No match in the text')}
          </div>
          {trial.matches.length > 0 && (
            <pre className={styles.marked}>{marked(sample, trial.matches)}</pre>
          )}
        </div>
      )}
      {trial.workspaces.map((one) => (
        <div key={one.name}>
          <strong>{one.name}</strong>
          {': '}
          {one.problem ?? t('{count} {count:match|matches}', { count: one.count })}
          {one.examples.length > 0 && (
            <code className={styles.examples}>{one.examples.join('  ')}</code>
          )}
        </div>
      ))}
    </div>
  );
}

export function managePatterns(workspaces: ScanWorkspace[]): Promise<unknown> {
  return openDialog((close) => <PatternsDialog workspaces={workspaces} close={() => close()} />);
}
