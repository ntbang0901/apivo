import { ChevronRight } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import type { KeystoreTools, KeystoreView } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { readKeystores, useKeystores } from '@/state/keystore';
import { withVault } from '@/state/vault';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { TextField } from '@/ui/TextField';
import { Checkbox } from '@/ui/Toggle';
import { toast } from '@/ui/toast';
import {
  blankDraft,
  configOf,
  credentialsOf,
  type Draft,
  destination,
  draftOf,
  draftProblem,
  freeStoreName,
  hasSession,
  secretNames,
} from './draft';
import { KINDS, kindAbout, kindName, type StoreKind } from './kinds';
import { AwsFields, CommandFields, OnePasswordFields } from './OtherFields';
import { signIn } from './signIn';
import styles from './stores.module.css';
import { VaultFields } from './VaultFields';

/** Connects a new store. Returns the connection ID, `null` when the user changes their mind. */
export async function addStore(): Promise<string | null> {
  if (useKeystores.getState().list === null) await readKeystores();
  const added = await openDialog<string>((close) => <StoreDialog close={close} />);
  return added ?? null;
}

export async function editStore(store: KeystoreView): Promise<void> {
  await openDialog<string>((close) => <StoreDialog store={store} close={close} />);
}

interface Props {
  store?: KeystoreView;
  close: (id?: string) => void;
}

function useTools() {
  const [tools, setTools] = useState<KeystoreTools | null>(null);
  const [round, setRound] = useState(0);
  useEffect(() => {
    let isGone = false;
    void call('keystore.tools', { again: round > 0 }).then(
      (found) => !isGone && setTools(found),
      () => !isGone && setTools(null),
    );
    return () => {
      isGone = true;
    };
  }, [round]);
  return { tools, lookAgain: () => setRound(round + 1) };
}

function StoreDialog({ store, close }: Props) {
  const { tools, lookAgain } = useTools();
  const [chosen, setChosen] = useState<{ kind: StoreKind; name: string } | null>(null);
  /** Only the fields touched. The program search may finish after the dialog opened. */
  const [typed, setTyped] = useState<Partial<Draft>>({});
  const draft = useMemo<Draft | null>(() => {
    const base = store ? draftOf(store) : chosen && blankDraft(chosen.kind, chosen.name, tools);
    return base && { ...base, ...typed };
  }, [store, chosen, tools, typed]);
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const taken = (useKeystores((stores) => stores.list) ?? [])
    .filter(({ id }) => id !== store?.id)
    .map(({ name }) => name);

  if (!draft) {
    const choose = (kind: StoreKind) => {
      const name = freeStoreName(kind === 'hashiCorp' ? 'Vault' : kindName(kind), taken);
      setChosen({ kind, name });
    };
    return (
      <Dialog title={t('Connect an external secret store')} onClose={() => close()} size="md">
        <ul className={styles.kinds}>
          {KINDS.filter(
            (kind) => tools?.programs !== false || kind === 'hashiCorp' || kind === 'aws',
          ).map((kind, at) => (
            <li key={kind}>
              <button
                type="button"
                className={styles.kind}
                data-first-focus={at === 0 || undefined}
                onClick={() => choose(kind)}
              >
                <span>
                  <strong>{kindName(kind)}</strong>
                  <span className={styles.about}>{kindAbout(kind)}</span>
                </span>
                <ChevronRight size={14} aria-hidden />
              </button>
            </li>
          ))}
        </ul>
      </Dialog>
    );
  }

  const change = (some: Partial<Draft>) => {
    setTyped({ ...typed, ...some });
    setProblem(null);
  };
  // Changing the server must not send the old key along, so it has to be retyped.
  const moved = store !== undefined && destination(configOf(draft)) !== destination(store.config);
  const filled = moved ? [] : (store?.filled ?? []);
  const fields = { draft, change, filled };
  const unfit = draftProblem(draft, taken);

  const submit = async () => {
    setBusy(true);
    setProblem(null);
    try {
      const params = {
        name: draft.name.trim(),
        config: configOf(draft),
        credentials: credentialsOf(draft),
        remember: draft.remember,
      };
      const id = await withVault(async () => {
        if (!store) return (await call('keystore.add', params)).id;
        await call('keystore.change', { id: store.id, ...params });
        return store.id;
      });
      if (id === undefined) return;
      close(id);
      await tryOut(id, params.name, !store);
    } catch (error) {
      setProblem(errorMessage(error));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog
      title={
        store
          ? t('Edit “{name}”', { name: store.name })
          : t('Connect {kind}', { kind: kindName(draft.kind) })
      }
      submitLabel={store ? t('Save') : t('Connect')}
      submitDisabled={unfit !== null}
      busy={busy}
      size="md"
      steady
      onClose={() => close()}
      onSubmit={() => void submit()}
    >
      {problem && <Banner kind="error">{problem}</Banner>}
      <TextField
        label={t('Store name')}
        value={draft.name}
        onChange={(name) => change({ name })}
        error={
          taken.includes(draft.name.trim()) ? t('A store with this name already exists') : null
        }
        data-first-focus
        // The dialog was already open from choosing the type, so focus is not moved here again.
        autoFocus={!store}
        selectOnFocus
      />
      {moved && secretNames(draft).length > 0 && (store?.filled.length ?? 0) > 0 && (
        <Banner kind="warn">
          {t(
            'The URL changed, so type the credentials again. The old ones are not sent to another machine.',
          )}
        </Banner>
      )}
      {draft.kind === 'hashiCorp' && <VaultFields {...fields} tools={tools} />}
      {draft.kind === 'aws' && <AwsFields {...fields} tools={tools} />}
      {draft.kind === 'onePassword' && (
        <OnePasswordFields {...fields} tools={tools} lookAgain={lookAgain} />
      )}
      {draft.kind === 'command' && (
        <CommandFields {...fields} tools={tools} lookAgain={lookAgain} />
      )}
      {hasSession(draft) && (
        <Checkbox
          label={t('Remember the sign-in on this machine')}
          checked={draft.remember}
          onChange={(remember) => change({ remember })}
        />
      )}
      {unfit && !problem && <p className={styles.unfit}>{unfit}</p>}
    </Dialog>
  );
}

/**
 * Checks right after saving, and signs in if the store needs it. On failure the connection is still saved.
 */
async function tryOut(id: string, name: string, isNew: boolean): Promise<void> {
  try {
    let reach = await withVault(() => call('keystore.check', { id }));
    if (reach && !reach.signedIn) {
      await readKeystores();
      const step = useKeystores.getState().list?.find((one) => one.id === id)?.step;
      if (step && (await signIn(id))) {
        reach = await withVault(() => call('keystore.check', { id }));
      }
    }
    if (!reach) return;
    const { signedIn, detail } = reach;
    toast(
      signedIn
        ? t('Store “{name}” is ready', { name })
        : t('Saved store “{name}” but not signed in yet', { name }),
      { kind: signedIn ? 'ok' : 'warn', description: detail },
    );
  } catch (error) {
    toast(
      isNew
        ? t("Saved store “{name}” but it doesn't work yet", { name })
        : t("Store “{name}” doesn't work yet", { name }),
      { kind: 'warn', description: errorMessage(error), timeout: 20_000 },
    );
  }
}
