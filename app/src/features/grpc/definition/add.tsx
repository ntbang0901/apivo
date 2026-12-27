import type { GrpcAdded, GrpcAddParams } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { useSession } from '@/state/session';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { toast, toastError } from '@/ui/toast';
import { sourcesFrom } from '../../import/sources';
import { Conflicts } from './Conflicts';

type Chosen = Pick<GrpcAddParams, 'files' | 'paths' | 'missing'>;

/** Những gì thêm vào định nghĩa: đường dẫn file và đường import. */
export interface Extra {
  files: string[];
  importPaths: string[];
}

const NOTHING: Extra = { files: [], importPaths: [] };

/** Chép vào workspace, hỏi trước khi đè lên file khác nội dung. `null` khi người dùng thôi. */
async function copyIn(chosen: Chosen): Promise<Extra | null> {
  let added: GrpcAdded = await call('grpc.add', chosen);
  if (added.conflicts.length) {
    const agreed = await openDialog<boolean>((close) => (
      <Conflicts conflicts={added.conflicts} close={close} />
    ));
    if (!agreed) return null;
    added = await call('grpc.add', { ...chosen, overwrite: true });
  }
  if (added.missed.length) {
    toast(t('Nơi vừa chọn không có {names}', { names: added.missed.join(', ') }), {
      kind: 'warn',
    });
  }
  return { files: added.files, importPaths: added.importPaths };
}

export async function addDropped(data: DataTransfer): Promise<Extra | null> {
  try {
    const sources = await sourcesFrom(data);
    const files = sources.flatMap((source) =>
      source.type === 'file' ? [{ path: source.name, content: source.content }] : [],
    );
    return files.length ? await copyIn({ files }) : null;
  } catch (error) {
    toastError(t('Chưa thêm được định nghĩa'), error);
    return null;
  }
}

/** Đường dẫn tính từ gốc workspace, `null` khi nằm ngoài. */
function inside(path: string): string | null {
  const root = useSession.getState().workspace?.path;
  return root && path.startsWith(`${root}/`) ? path.slice(root.length + 1) : null;
}

/** Nằm ngoài workspace thì chép vào (mặc định) hay dùng tại chỗ. */
async function place(paths: string[], asFolder: boolean): Promise<Extra | null> {
  const known = paths.map(inside);
  if (known.every((path) => path !== null)) {
    const files = known as string[];
    return { files, importPaths: asFolder ? files : [] };
  }
  const how = await openDialog<'copy' | 'keep'>((close) => (
    <Dialog
      title={t('File nằm ngoài workspace')}
      description={t(
        'Chép vào workspace thì người cùng làm cũng có. Dùng tại chỗ thì ghi đường dẫn đầy đủ, máy khác không có file đó.',
      )}
      submitLabel={t('Chép vào workspace')}
      extra={<Button onClick={() => close('keep')}>{t('Dùng tại chỗ')}</Button>}
      onClose={() => close()}
      onSubmit={() => close('copy')}
    />
  ));
  if (how === 'keep') return { files: paths, importPaths: asFolder ? paths : [] };
  return how === 'copy' ? copyIn({ paths }) : null;
}

export async function pickFiles(): Promise<Extra | null> {
  try {
    const paths = await platform.pickFiles({
      title: t('Chọn file .proto'),
      many: true,
      types: [{ name: 'Protobuf', extensions: ['proto', 'protoset', 'pb'] }],
    });
    return paths.length ? await place(paths, false) : null;
  } catch (error) {
    toastError(t('Chưa thêm được định nghĩa'), error);
    return null;
  }
}

export async function pickFolder(): Promise<Extra | null> {
  try {
    const path = await platform.pickFolder({ title: t('Chọn thư mục chứa file .proto') });
    return path ? await place([path], true) : null;
  } catch (error) {
    toastError(t('Chưa thêm được định nghĩa'), error);
    return null;
  }
}

/** Đường import: thư mục mà các dòng `import` tính từ đó. */
export async function pickImportFolder(): Promise<Extra | null> {
  const found = await pickFolder();
  return found && { ...NOTHING, importPaths: found.importPaths };
}

/** Chọn thư mục chứa các file đang thiếu, chỉ chép phần cần. */
export async function pickMissing(missing: string[]): Promise<Extra | null> {
  try {
    const path = await platform.pickFolder({
      title: t('Chọn thư mục chứa {name}', { name: missing[0] ?? '' }),
    });
    if (!path) return null;
    const own = inside(path);
    if (own !== null) return { files: [], importPaths: [own] };
    return await copyIn({ paths: [path], missing });
  } catch (error) {
    toastError(t('Chưa thêm được định nghĩa'), error);
    return null;
  }
}
