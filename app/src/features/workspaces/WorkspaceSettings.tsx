import clsx from 'clsx';
import { Archive, FolderInput, FolderOpen, SlidersHorizontal, Trash2 } from 'lucide-react';
import type { ReactNode } from 'react';
import type { WorkspaceInfo } from '@/engine/api';
import { DocsEditor } from '@/features/parts/DocsEditor';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { PathText } from '@/shell/PathText';
import { ScratchOnly } from '@/shell/Scratch';
import { setArchived, startMoving, startRemoving } from '@/shell/workspaceActions';
import { changeWorkspace, useSession } from '@/state/session';
import { useTree } from '@/state/tree';
import { useVariables } from '@/state/variables';
import { useKnown } from '@/state/workspaces';
import { Button } from '@/ui/Button';
import { Select } from '@/ui/Select';
import { TextField } from '@/ui/TextField';
import { toastError } from '@/ui/toast';
import { LookPicker } from './LookPicker';
import { useTyped } from './useTyped';
import styles from './WorkspaceSettings.module.css';

/** Tab của workspace đang mở. */
export function WorkspaceSettings() {
  const workspace = useSession((state) => state.workspace);
  if (!workspace) return null;
  return (
    <div className={styles.page}>
      <div className={styles.column}>
        <header>
          <h2 className={styles.title}>{t('Cài đặt workspace')}</h2>
          <p className={styles.about}>
            {t('Thay đổi được lưu ngay vào file s1post.yaml, trừ khi có ghi chú khác.')}
          </p>
        </header>
        {workspace.scratch ? <ScratchOnly /> : <Name workspace={workspace} />}
        {!workspace.scratch && <Folder workspace={workspace} />}
        <DefaultEnvironment workspace={workspace} />
        <Part title={t('Màu riêng')}>
          <LookPicker workspace={workspace} />
        </Part>
        <Part title={t('Mô tả')}>
          <Description workspace={workspace} />
        </Part>
        {!workspace.scratch && <Leaving workspace={workspace} />}
      </div>
    </div>
  );
}

export function WorkspaceSettingsLabel() {
  return (
    <>
      <SlidersHorizontal size={14} aria-hidden />
      <span>{t('Cài đặt workspace')}</span>
    </>
  );
}

interface Props {
  workspace: WorkspaceInfo;
}

function Part({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className={styles.part}>
      <h3 className={styles.heading}>{title}</h3>
      {children}
    </section>
  );
}

function Name({ workspace: { id, name } }: Props) {
  const [text, setText] = useTyped({
    key: `workspace name ${id}`,
    saved: name,
    problem: t('Chưa đổi được tên'),
    isValid: (text) => text.trim() !== '',
    save: async (text) => (await changeWorkspace({ id, name: text })).name,
  });
  return (
    <TextField
      label={t('Tên')}
      value={text}
      onChange={setText}
      error={text.trim() ? null : t('Workspace phải có tên.')}
    />
  );
}

function Folder({ workspace }: Props) {
  return (
    <Part title={t('Thư mục')}>
      <div className={styles.buttons}>
        <PathText path={workspace.path} className={clsx(styles.path, 'selectable')} />
        <div className={styles.buttons}>
          <Button icon={FolderOpen} onClick={() => void platform.reveal(workspace.path)}>
            {t('Xem trong thư mục')}
          </Button>
          <Button icon={FolderInput} onClick={() => void startMoving(workspace)}>
            {t('Chuyển…')}
          </Button>
        </div>
      </div>
    </Part>
  );
}

function DefaultEnvironment({ workspace: { id, environment } }: Props) {
  const { environments, nodes } = useTree();
  const isGone = environment !== null && !environments.includes(environment);
  const choose = (next: string) =>
    void changeWorkspace({ id, environment: next }).catch((error) =>
      toastError(t('Chưa đổi được'), error),
    );
  return (
    <Part title={t('Môi trường mặc định')}>
      <Select
        label={t('Môi trường mặc định')}
        className={styles.select ?? ''}
        value={environment ?? ''}
        options={[
          { value: '', label: t('Không chọn sẵn') },
          ...environments.map((id) => ({ value: id, label: nodes[id]?.name ?? id })),
          ...(isGone ? [{ value: environment, label: t('Môi trường đã bị xóa') }] : []),
        ]}
        onChange={choose}
      />
      <p className={styles.hint}>
        {t('Được chọn sẵn cho người mở workspace này lần đầu. Môi trường bạn đang dùng không đổi.')}
      </p>
    </Part>
  );
}

function Description({ workspace: { id, description } }: Props) {
  const variables = useVariables(null);
  const [text, setText] = useTyped({
    key: `workspace description ${id}`,
    saved: description,
    problem: t('Chưa lưu được mô tả'),
    save: async (text) => (await changeWorkspace({ id, description: text })).description,
  });
  return (
    <div className={styles.docs}>
      <DocsEditor
        id={`workspace ${id}`}
        description={text}
        onDescription={setText}
        variables={variables}
      />
    </div>
  );
}

function Leaving({ workspace }: Props) {
  const archived = useKnown(({ list }) => list.find(({ id }) => id === workspace.id)?.archivedAt);
  return (
    <Part title={t('Không dùng nữa')}>
      <div className={styles.buttons}>
        <Button icon={Archive} onClick={() => void setArchived(workspace, !archived)}>
          {archived ? t('Bỏ lưu trữ') : t('Lưu trữ')}
        </Button>
        <Button icon={Trash2} variant="danger" onClick={() => void startRemoving(workspace)}>
          {t('Xóa workspace…')}
        </Button>
      </div>
      <p className={styles.hint}>
        {archived
          ? t('Workspace này đang được lưu trữ nên không hiện trong các danh sách.')
          : t('Lưu trữ chỉ ẩn workspace khỏi các danh sách, file còn nguyên và lấy lại được.')}
      </p>
    </Part>
  );
}
