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
    if (!exists) throw new Error(t('không thấy thư mục {path}', { path }));
    // Mở một thư mục con của workspace thì ý là chính workspace đó.
    if (inside) return await openWorkspace(inside);
    const agreed = await confirm({
      title: t('Tạo workspace trong thư mục này?'),
      message: hasFiles
        ? t(
            '{path} chưa phải là workspace. App sẽ thêm file s1post.yaml vào đó và không đụng tới file nào khác.',
            { path },
          )
        : t('{path} chưa phải là workspace. App sẽ tạo file s1post.yaml trong đó.', { path }),
      confirmLabel: t('Tạo workspace'),
    });
    if (!agreed) return false;
    await createWorkspace(path, lastPart(path));
    return true;
  } catch (error) {
    toastError(t('Chưa mở được thư mục'), error);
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
  const path = await platform.pickFolder({ title: t('Mở thư mục') });
  if (path) await openPath(path);
}
