import { FolderOpen } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { Comparison, RemoteSpace, ServerView, Sharing } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { openWorkspace, useSession } from '@/state/session';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { Banner } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { Spinner } from '@/ui/Spinner';
import { TextField } from '@/ui/TextField';
import { Segmented } from '@/ui/Toggle';
import { toast } from '@/ui/toast';
import { AccessField } from './AccessField';
import { isLinked, useSync } from './state';
import styles from './sync.module.css';

type Choice = 'new' | 'join' | 'checkout';

interface Props {
  server: ServerView;
  /** Signed in for the first time, so most likely here for what the team already shares. */
  joining?: boolean;
  done: () => void;
  close: () => void;
}

/** The last step: upload the open workspace, connect it to an existing one, or download one. */
export function WorkspaceStep({ server, joining = false, done, close }: Props) {
  const workspace = useSession((session) => session.workspace);
  const state = useSync((sync) => sync.state);
  // The scratch area is in the app's folder and cannot be shared with a team.
  const canLink = workspace !== null && !workspace.scratch && !isLinked(state);
  const [spaces, setSpaces] = useState<RemoteSpace[] | null>(null);
  const [choice, setChoice] = useState<Choice>(canLink && !joining ? 'new' : 'checkout');
  const [access, setAccess] = useState<Sharing>('teamEdit');
  const [picked, setPicked] = useState('');
  const [path, setPath] = useState<string | null>(null);
  const [suggested, setSuggested] = useState('');
  const [preview, setPreview] = useState<Comparison | null>(null);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);

  useEffect(() => {
    call('remote.workspaces', { server: server.id })
      .then((found) => {
        setSpaces(found);
        setPicked((now) => now || (found[0]?.id ?? ''));
      })
      .catch((error) => setFailure(errorMessage(error)));
  }, [server.id]);
  const space = spaces?.find((one) => one.id === picked);
  const nameOf = (one: RemoteSpace) => one.name ?? t('Partially shared workspace');
  useEffect(() => {
    if (choice !== 'checkout' || !space) return;
    let stale = false;
    call('workspace.suggest', { name: space.name ?? 'workspace' })
      .then((found) => !stale && setSuggested(found))
      .catch(() => {});
    return () => {
      stale = true;
    };
  }, [choice, space]);
  useEffect(() => {
    setPreview(null);
    if (choice === 'checkout' || (choice === 'join' && !picked)) return;
    let stale = false;
    const target = choice === 'join' ? { workspace: picked } : {};
    call('sync.preview', { server: server.id, ...target })
      .then((found) => !stale && setPreview(found))
      .catch((error) => !stale && setFailure(errorMessage(error)));
    return () => {
      stale = true;
    };
  }, [choice, picked, server.id]);

  const folder = path ?? suggested;
  const submit = async () => {
    setBusy(true);
    setFailure(null);
    try {
      if (choice === 'checkout') {
        const made = await call('sync.checkout', {
          server: server.id,
          workspace: picked,
          path: folder,
        });
        await openWorkspace(made.path);
        if (made.complete) {
          toast(t('Workspace downloaded'), { kind: 'ok', description: made.path });
        } else {
          toast(t('Workspace partially downloaded'), {
            kind: 'warn',
            description: t(
              'The connection was lost. The rest downloads when the server is reachable again.',
            ),
          });
        }
      } else {
        const target = choice === 'join' ? { workspace: picked } : { access };
        useSync.setState({ state: await call('sync.connect', { server: server.id, ...target }) });
        toast(t('Connected to the server'), { kind: 'ok' });
      }
      done();
    } catch (error) {
      setFailure(errorMessage(error));
      setBusy(false);
    }
  };
  const choices = [
    ...(canLink
      ? [
          { value: 'new' as const, label: t('Create on server') },
          { value: 'join' as const, label: t('Connect to existing') },
        ]
      : []),
    { value: 'checkout' as const, label: t('Download') },
  ];
  const needsSpace = choice !== 'new';
  return (
    <Dialog
      title={t('Choose a workspace')}
      description={t('Signed in to {server} as {name}.', {
        server: server.name,
        name: server.account?.login ?? '',
      })}
      size="md"
      submitLabel={
        choice === 'checkout' ? t('Download') : choice === 'join' ? t('Connect') : t('Upload')
      }
      submitDisabled={(needsSpace && !space) || (choice === 'checkout' && !folder.trim())}
      busy={busy}
      waiting={busy}
      onClose={close}
      onSubmit={() => void submit()}
    >
      <div className={styles.form} data-step="workspace">
        {choices.length > 1 && (
          <Segmented<Choice>
            size="md"
            label={t('What to do with this workspace')}
            value={choice}
            options={choices}
            onChange={(next) => {
              setChoice(next);
              setFailure(null);
            }}
          />
        )}
        {needsSpace && !spaces && !failure && <Spinner />}
        {needsSpace && spaces?.length === 0 && (
          <Banner>{t('There are no workspaces you can access on this server yet.')}</Banner>
        )}
        {needsSpace && spaces && spaces.length > 0 && (
          <Select
            label={t('Workspace on server')}
            value={picked}
            options={spaces.map((one) => ({
              value: one.id,
              label: nameOf(one),
              description: t('{count} {count:item|items}', { count: one.items }),
            }))}
            onChange={setPicked}
          />
        )}
        {choice === 'checkout' && (
          <TextField
            label={t('New folder on this machine')}
            mono
            value={folder}
            onChange={setPath}
            action={
              <Button
                icon={FolderOpen}
                onClick={async () => {
                  const found = await platform.pickFolder({ title: t('Choose an empty folder') });
                  if (found) setPath(found);
                }}
              >
                {t('Choose…')}
              </Button>
            }
          />
        )}
        {preview && choice === 'new' && (
          <p className={styles.words}>
            {t('Creates “{name}” on the server and uploads {count} {count:item|items}.', {
              name: workspace?.name ?? '',
              count: preview.here,
            })}
          </p>
        )}
        {choice === 'new' && <AccessField value={access} onChange={setAccess} />}
        {preview && choice === 'join' && (
          <p className={styles.words}>
            {t(
              "{here} on this machine, {there} on the server: {same} identical, {differ} different. You'll choose a version for each different item. Items that exist on one side only are copied to the other.",
              preview as unknown as Record<string, number>,
            )}
          </p>
        )}
        {choice !== 'checkout' && state?.git && (
          <Banner>
            {t(
              'This workspace is in a Git repository, so it only syncs when you choose to. Otherwise, switching branches would send those file changes to your whole team.',
            )}
          </Banner>
        )}
        {failure && <Banner kind="error">{failure}</Banner>}
      </div>
    </Dialog>
  );
}
