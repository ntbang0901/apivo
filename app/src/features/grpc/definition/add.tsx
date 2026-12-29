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

/** What gets added to a definition: file paths and import paths. */
export interface Extra {
  files: string[];
  importPaths: string[];
}

const NOTHING: Extra = { files: [], importPaths: [] };

/**
 * Copies into the workspace, asking before overwriting a file with different content. `null` when the user
 * gives up.
 */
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
    toast(t('The chosen place does not contain {names}', { names: added.missed.join(', ') }), {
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
    toastError(t('Could not add the definition'), error);
    return null;
  }
}

/** Path from the workspace root, `null` when outside. */
function inside(path: string): string | null {
  const root = useSession.getState().workspace?.path;
  return root && path.startsWith(`${root}/`) ? path.slice(root.length + 1) : null;
}

/** Outside the workspace, copy it in (default) or use it in place. */
async function place(paths: string[], asFolder: boolean): Promise<Extra | null> {
  const known = paths.map(inside);
  if (known.every((path) => path !== null)) {
    const files = known as string[];
    return { files, importPaths: asFolder ? files : [] };
  }
  const how = await openDialog<'copy' | 'keep'>((close) => (
    <Dialog
      title={t('Files are outside the workspace')}
      description={t(
        'Copied into the workspace, teammates get them too. Used in place, the full path is saved and other machines do not have the files.',
      )}
      submitLabel={t('Copy into workspace')}
      extra={<Button onClick={() => close('keep')}>{t('Use in place')}</Button>}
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
      title: t('Choose a .proto file'),
      many: true,
      types: [{ name: 'Protobuf', extensions: ['proto', 'protoset', 'pb'] }],
    });
    return paths.length ? await place(paths, false) : null;
  } catch (error) {
    toastError(t('Could not add the definition'), error);
    return null;
  }
}

export async function pickFolder(): Promise<Extra | null> {
  try {
    const path = await platform.pickFolder({ title: t('Choose the folder with .proto files') });
    return path ? await place([path], true) : null;
  } catch (error) {
    toastError(t('Could not add the definition'), error);
    return null;
  }
}

/** Import path: the folder `import` lines are resolved from. */
export async function pickImportFolder(): Promise<Extra | null> {
  const found = await pickFolder();
  return found && { ...NOTHING, importPaths: found.importPaths };
}

/** Choose the folder holding the missing files, copying only what is needed. */
export async function pickMissing(missing: string[]): Promise<Extra | null> {
  try {
    const path = await platform.pickFolder({
      title: t('Choose the folder that contains {name}', { name: missing[0] ?? '' }),
    });
    if (!path) return null;
    const own = inside(path);
    if (own !== null) return { files: [], importPaths: [own] };
    return await copyIn({ paths: [path], missing });
  } catch (error) {
    toastError(t('Could not add the definition'), error);
    return null;
  }
}
