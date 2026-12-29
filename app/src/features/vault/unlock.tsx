import { useEffect, useState } from 'react';
import { create } from 'zustand';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { onEngine } from '@/state/events';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { TextField } from '@/ui/TextField';
import { toast } from '@/ui/toast';
import styles from './dialogs.module.css';
import { changePassword } from './password';
import { resetVault } from './reset';

/** `later` means the user set the question aside unanswered. */
type Unlocked = boolean | 'later';

interface Asking {
  answer: Promise<Unlocked>;
  close: (opened: boolean) => void;
  /** Only waiting sends, none of the user's own actions. */
  forSends: boolean;
}

let asking: Asking | null = null;

/** Can be set aside when everywhere waiting has a way to reopen the question. */
const useWaitable = create(() => ({ canWait: false }));

/**
 * However many places need it, the password is asked once. `item` is the item needed, `canWait` means the
 * question can be set aside since it can be reopened.
 */
export function askToUnlock(item?: string, canWait = false): Promise<Unlocked> {
  if (asking) {
    asking.forSends &&= item !== undefined;
    if (!canWait) useWaitable.setState({ canWait });
    return asking.answer;
  }
  useWaitable.setState({ canWait });
  let close: (opened: boolean) => void = () => {};
  const answer = openDialog<Unlocked>((done) => {
    close = done;
    return <Unlock item={item} close={done} />;
  }).then((opened) => {
    asking = null;
    return opened ?? false;
  });
  asking = { answer, close, forSends: item !== undefined };
  return answer;
}

/** No send is waiting any more. If the user pressed unlock themselves the dialog stays. */
export function stopAsking(): void {
  if (asking?.forSends) asking.close(false);
}

interface Props {
  item: string | undefined;
  close: (opened: Unlocked) => void;
}

function Unlock({ item, close }: Props) {
  const canWait = useWaitable((state) => state.canWait);
  const later = canWait ? () => close('later') : undefined;
  const [words, setWords] = useState('');
  const [recovery, setRecovery] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  // Another window just opened the vault, so there is nothing to ask here. The engine has to be asked
  // directly: the question can arrive before the news that the vault locked, when the copy held in `useVault`
  // still says open.
  // biome-ignore lint/correctness/useExhaustiveDependencies: `close` is always this dialog's
  useEffect(() => {
    let isGone = false;
    const look = () =>
      void call('vault.state').then(
        ({ locked }) => !isGone && !locked && close(true),
        () => {},
      );
    look();
    const stops = [onEngine('vaultChanged', look), onEngine('resync', look)];
    return () => {
      isGone = true;
      for (const stop of stops) stop();
    };
  }, []);

  const submit = async () => {
    setBusy(true);
    try {
      await call('vault.unlock', { words, recovery });
      close(true);
      if (recovery) {
        toast(t('Vault unlocked with the recovery code'), {
          kind: 'ok',
          description: t("Set a new password so you won't need the code next time."),
          action: { label: t('Set a new password…'), run: () => void changePassword(words) },
          timeout: 20_000,
        });
      }
    } catch (error) {
      setProblem(errorMessage(error));
      setBusy(false);
    }
  };
  const change = (text: string) => {
    setWords(text);
    setProblem(null);
  };
  return (
    <Dialog
      title={t('Unlock the vault')}
      description={
        item === undefined
          ? undefined
          : t('A request is waiting for “{name}”. It continues once you unlock.', { name: item })
      }
      submitLabel={t('Unlock')}
      submitDisabled={!words.trim()}
      busy={busy}
      onClose={() => close(false)}
      onDismiss={later}
      onSubmit={() => void submit()}
      steady={later !== undefined}
      extra={
        later && (
          <Button variant="ghost" onClick={later}>
            {t('Later')}
          </Button>
        )
      }
    >
      {recovery ? (
        <TextField
          key="code"
          label={t('Recovery code')}
          mono
          autoFocus
          value={words}
          onChange={change}
          error={problem}
          hint={t('Upper or lower case, with or without dashes.')}
        />
      ) : (
        <TextField
          key="password"
          label={t('Vault password')}
          type="password"
          autoFocus
          value={words}
          onChange={change}
          error={problem}
        />
      )}
      <button
        type="button"
        className={styles.link}
        onClick={() => {
          change('');
          setRecovery(!recovery);
        }}
      >
        {recovery ? t('Use the password') : t('Forgot the password? Use the recovery code')}
      </button>
      {recovery && (
        <button
          type="button"
          className={styles.link}
          onClick={() => void resetVault().then((done) => done && close(true))}
        >
          {t('Lost the recovery code too? Reset the vault…')}
        </button>
      )}
    </Dialog>
  );
}
