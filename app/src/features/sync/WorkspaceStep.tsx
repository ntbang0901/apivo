import { FolderOpen } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { Comparison, RemoteSpace, ServerView } from '@/engine/api';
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
import { isLinked, useSync } from './state';
import styles from './sync.module.css';

type Choice = 'new' | 'join' | 'checkout';

interface Props {
  server: ServerView;
  done: () => void;
  close: () => void;
}

/** Bước cuối: đưa workspace đang mở lên, nối nó với một cái có sẵn, hay tải một cái về. */
export function WorkspaceStep({ server, done, close }: Props) {
  const workspace = useSession((session) => session.workspace);
  const state = useSync((sync) => sync.state);
  // Khu nháp nằm trong thư mục của app, không đưa lên cho nhóm được.
  const canLink = workspace !== null && !workspace.scratch && !isLinked(state);
  const [spaces, setSpaces] = useState<RemoteSpace[] | null>(null);
  const [choice, setChoice] = useState<Choice>(canLink ? 'new' : 'checkout');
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
  const nameOf = (one: RemoteSpace) => one.name ?? t('Workspace chỉ được xem một phần');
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
          toast(t('Đã tải workspace về'), { kind: 'ok', description: made.path });
        } else {
          toast(t('Workspace chưa về đủ'), {
            kind: 'warn',
            description: t('Mạng đứt giữa chừng. Phần còn lại tự về khi nối lại được.'),
          });
        }
      } else {
        const target = choice === 'join' ? { workspace: picked } : {};
        useSync.setState({ state: await call('sync.connect', { server: server.id, ...target }) });
        toast(t('Đã nối với server'), { kind: 'ok' });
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
          { value: 'new' as const, label: t('Đưa lên mới') },
          { value: 'join' as const, label: t('Nối với bản có sẵn') },
        ]
      : []),
    { value: 'checkout' as const, label: t('Tải về máy') },
  ];
  const needsSpace = choice !== 'new';
  return (
    <Dialog
      title={t('Chọn workspace')}
      description={t('Đã đăng nhập vào {server} với tên {name}.', {
        server: server.name,
        name: server.account?.login ?? '',
      })}
      size="md"
      submitLabel={
        choice === 'checkout' ? t('Tải về') : choice === 'join' ? t('Nối') : t('Đưa lên')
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
            label={t('Làm gì với workspace')}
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
          <Banner>{t('Server chưa có workspace nào bạn được xem.')}</Banner>
        )}
        {needsSpace && spaces && spaces.length > 0 && (
          <Select
            label={t('Workspace trên server')}
            value={picked}
            options={spaces.map((one) => ({
              value: one.id,
              label: nameOf(one),
              description: t('{count} mục', { count: one.items }),
            }))}
            onChange={setPicked}
          />
        )}
        {choice === 'checkout' && (
          <TextField
            label={t('Thư mục mới trên máy này')}
            mono
            value={folder}
            onChange={setPath}
            action={
              <Button
                icon={FolderOpen}
                onClick={async () => {
                  const found = await platform.pickFolder({ title: t('Chọn thư mục trống') });
                  if (found) setPath(found);
                }}
              >
                {t('Chọn…')}
              </Button>
            }
          />
        )}
        {preview && choice === 'new' && (
          <p className={styles.words}>
            {t('Tạo workspace “{name}” trên server và đưa {count} mục lên.', {
              name: workspace?.name ?? '',
              count: preview.here,
            })}
          </p>
        )}
        {preview && choice === 'join' && (
          <p className={styles.words}>
            {t(
              'Ở máy này {here} mục, trên server {there} mục, {same} giống nhau, {differ} khác. Mục khác nhau sẽ được hỏi, mục chỉ có một bên thì chép sang bên kia.',
              preview as unknown as Record<string, number>,
            )}
          </p>
        )}
        {choice !== 'checkout' && state?.git && (
          <Banner>
            {t(
              'Workspace này nằm trong một repo Git, nên chỉ đồng bộ khi bạn bấm: đổi nhánh sẽ đổi nhiều file, tự gửi là đẩy nhầm cho cả nhóm.',
            )}
          </Banner>
        )}
        {failure && <Banner kind="error">{failure}</Banner>}
      </div>
    </Dialog>
  );
}
