import { call } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { confirm } from '@/ui/dialogs';
import { toastError } from '@/ui/toast';
import { createWorkspace, openWorkspace, start } from './session';
import { lastPart } from './workspaces';

/**
 * Mở một thư mục bất kỳ, từ dòng lệnh, từ hộp chọn thư mục hoặc do kéo vào. Thư mục chưa phải workspace
 * thì hỏi rồi mới thêm file của app vào đó.
 */
export async function openPath(given: string): Promise<boolean> {
  try {
    const { path, exists, isWorkspace, hasFiles, inside } = await call('workspace.inspect', {
      path: given,
    });
    if (isWorkspace) return await openWorkspace(path);
    if (!exists) throw new Error(t("the folder {path} doesn't exist", { path }));
    // Mở một thư mục con của workspace thì ý là chính workspace đó.
    if (inside) return await openWorkspace(inside);
    const agreed = await confirm({
      title: t('Create a workspace in this folder?'),
      message: hasFiles
        ? t(
            '{path} is not a workspace yet. The app adds an {manifest} file there and touches nothing else.',
            { path },
          )
        : t('{path} is not a workspace yet. The app creates an {manifest} file there.', { path }),
      confirmLabel: t('Create workspace'),
    });
    if (!agreed) return false;
    return await createWorkspace(path, lastPart(path));
  } catch (error) {
    toastError(t("Couldn't open the folder"), error);
    return false;
  }
}

/**
 * Mở app, có thể kèm thư mục mà người dùng đưa tới. Thư mục chưa phải workspace thì vẫn mở app như
 * thường rồi mới hỏi, thay vì chỉ báo là không mở được.
 */
export async function startAt(given: string | null): Promise<void> {
  const place = given ? await call('workspace.inspect', { path: given }).catch(() => null) : null;
  if (!given || !place?.exists || place.isWorkspace) return start(given);
  if (place.inside) return start(place.inside);
  await start();
  await openPath(given);
}

export async function pickAndOpen(): Promise<void> {
  const path = await platform.pickFolder({ title: t('Open folder') });
  if (path) await openPath(path);
}
