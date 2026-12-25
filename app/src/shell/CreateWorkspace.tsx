import {
  FlaskConical,
  Folder,
  GitBranch,
  GraduationCap,
  type LucideIcon,
  ServerCog,
} from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type { FolderInfo, Template } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { createWorkspace, openWorkspace } from '@/state/session';
import { lastPart } from '@/state/workspaces';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { TextField } from '@/ui/TextField';
import styles from './CreateWorkspace.module.css';
import { CloneProgress, cloneInto, useClone } from './cloning';

export type Source = 'empty' | Template | 'git';

const SOURCES: { value: Source; icon: LucideIcon; name: () => string; about: () => string }[] = [
  {
    value: 'empty',
    icon: Folder,
    name: () => t('Trống'),
    about: () => t('Bắt đầu từ đầu, chưa có gì bên trong.'),
  },
  {
    value: 'project',
    icon: ServerCog,
    name: () => t('Dự án API'),
    about: () =>
      t(
        'Ba môi trường Dev, Staging, Production và một bộ request mẫu. Sửa địa chỉ thành server của bạn.',
      ),
  },
  {
    value: 'testing',
    icon: FlaskConical,
    name: () => t('Kiểm thử'),
    about: () =>
      t('Request có sẵn kiểm tra và một file dữ liệu CSV. Gửi tới jsonplaceholder.typicode.com.'),
  },
  {
    value: 'playground',
    icon: GraduationCap,
    name: () => t('Học thử'),
    about: () =>
      t(
        'Bảy bài ngắn, gửi được ngay, không cần khóa. Gửi tới jsonplaceholder.typicode.com, dummyjson.com và api.open-meteo.com.',
      ),
  },
  {
    value: 'git',
    icon: GitBranch,
    name: () => t('Từ Git'),
    about: () => t('Lấy một repo về bằng Git và tài khoản Git có sẵn trên máy này.'),
  },
];

/** `git@host:nhom/kho.git` thành `kho`. */
const repoName = (url: string) =>
  url
    .trim()
    .replace(/[\\/]+$/, '')
    .split(/[\\/:]/)
    .at(-1)
    ?.replace(/\.git$/, '') ?? '';

interface Props {
  initial: Source;
  close: () => void;
}

export function CreateWorkspace({ initial, close }: Props) {
  const [source, setSource] = useState(initial);
  const [name, setName] = useState('');
  const [url, setUrl] = useState('');
  const [chosen, setChosen] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const clone = useClone();
  const isGit = source === 'git';
  const title = isGit ? repoName(url) : name.trim();
  const suggested = useSuggestion(title);
  const path = chosen ?? suggested;
  const folder = useFolder(path);
  const opens = !isGit && folder?.isWorkspace === true;

  const submit = async () => {
    setBusy(true);
    setProblem(null);
    try {
      if (isGit) await cloneInto(url.trim(), path, clone.begin());
      else if (opens) await openWorkspace(path);
      else await createWorkspace(path, title, source === 'empty' ? undefined : source);
      close();
    } catch (error) {
      if (!clone.isStopped()) setProblem(errorMessage(error));
      setBusy(false);
      clone.end();
    }
  };
  const pick = async () => {
    const picked = await platform.pickFolder({ title: t('Chọn thư mục') });
    if (picked) setChosen(picked);
  };
  const leave = () => {
    // Đang lấy từ Git thì đóng hộp là dừng, không để nó chạy tiếp mà không ai thấy.
    clone.stop();
    close();
  };

  return (
    <Dialog
      title={t('Tạo workspace')}
      description={t('Mỗi workspace là một thư mục chứa các file đọc được, đưa vào Git được.')}
      size="md"
      submitLabel={submitLabel(isGit, opens)}
      submitDisabled={!path || (!opens && !title)}
      busy={busy}
      onClose={leave}
      onSubmit={() => void submit()}
    >
      <Sources value={source} disabled={busy} onChange={setSource} />
      {isGit ? (
        <TextField
          key="url"
          label={t('Địa chỉ Git')}
          value={url}
          onChange={setUrl}
          mono
          disabled={busy}
          placeholder="https://github.com/nhom/kho.git"
          data-first-focus
        />
      ) : (
        <TextField
          key="name"
          label={t('Tên')}
          value={name}
          onChange={setName}
          disabled={busy}
          placeholder={t('Ví dụ: Dự án thanh toán')}
          data-first-focus
        />
      )}
      <TextField
        label={t('Thư mục')}
        value={path}
        onChange={setChosen}
        mono
        disabled={busy}
        error={problem}
        hint={hintFor(folder, isGit)}
        action={
          <Button disabled={busy} onClick={() => void pick()}>
            {t('Chọn…')}
          </Button>
        }
      />
      {clone.job && <CloneProgress job={clone.job} onStop={clone.stop} />}
    </Dialog>
  );
}

function submitLabel(isGit: boolean, opens: boolean): string {
  if (isGit) return t('Lấy về');
  return opens ? t('Mở') : t('Tạo');
}

/** Thư mục còn trống trong `~/s1post`, đặt theo tên. */
function useSuggestion(name: string): string {
  const [path, setPath] = useState('');
  useEffect(() => {
    let stale = false;
    call('workspace.suggest', { name: name || 'workspace' })
      .then((next) => !stale && setPath(next))
      .catch(() => {});
    return () => {
      stale = true;
    };
  }, [name]);
  return path;
}

function useFolder(path: string): FolderInfo | null {
  const [folder, setFolder] = useState<FolderInfo | null>(null);
  useEffect(() => {
    let stale = false;
    if (!path) return;
    call('workspace.inspect', { path })
      .then((info) => !stale && setFolder(info))
      // Đường dẫn đang gõ dở thì chưa nói được gì về nó.
      .catch(() => !stale && setFolder(null));
    return () => {
      stale = true;
    };
  }, [path]);
  return folder;
}

function hintFor(folder: FolderInfo | null, isGit: boolean): string {
  if (isGit) return t('Thư mục này phải trống hoặc chưa có.');
  if (folder?.isWorkspace) return t('Thư mục này đã là một workspace, bấm Mở để dùng tiếp.');
  if (folder?.inside) {
    return t('Thư mục này nằm trong workspace {name}. Hai workspace vẫn tách riêng nhau.', {
      name: lastPart(folder.inside),
    });
  }
  if (folder?.hasFiles)
    return t('Thư mục đang có file khác. App chỉ thêm file của mình, không đụng vào chúng.');
  return t('Thư mục sẽ được tạo nếu chưa có.');
}

interface SourcesProps {
  value: Source;
  disabled: boolean;
  onChange: (source: Source) => void;
}

function Sources({ value, disabled, onChange }: SourcesProps) {
  const row = useRef<HTMLDivElement>(null);
  const current = SOURCES.findIndex((source) => source.value === value);
  const move = (step: number) => {
    const next = (current + step + SOURCES.length) % SOURCES.length;
    const source = SOURCES[next];
    if (!source) return;
    onChange(source.value);
    row.current?.querySelectorAll('button')[next]?.focus();
  };
  return (
    <div className={styles.sources}>
      <div
        ref={row}
        role="radiogroup"
        aria-label={t('Bắt đầu từ')}
        className={styles.row}
        onKeyDown={(event) => {
          const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
          if (!step) return;
          event.preventDefault();
          move(step);
        }}
      >
        {SOURCES.map(({ value: own, icon: Icon, name }) => (
          // biome-ignore lint/a11y/useSemanticElements: ô chọn có hình không vẽ được bằng input radio
          <button
            key={own}
            type="button"
            role="radio"
            aria-checked={own === value}
            tabIndex={own === value ? 0 : -1}
            disabled={disabled}
            className={styles.source}
            onClick={() => onChange(own)}
          >
            <Icon size={20} strokeWidth={1.6} aria-hidden />
            {name()}
          </button>
        ))}
      </div>
      <p className={styles.about}>{SOURCES[current]?.about()}</p>
    </div>
  );
}
