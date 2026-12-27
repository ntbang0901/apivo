import { openDialog } from '@/ui/dialogs';
import { CreateWorkspace } from './CreateWorkspace';
import type { Source } from './Sources';

export { pickAndOpen } from '@/state/opening';

/**
 * Hộp tạo workspace. `source` là kiểu được chọn sẵn, ví dụ mẫu học thử. `importWith` là lệnh mở chỗ nhận
 * dữ liệu khi chọn kiểu "Từ app khác".
 */
export async function startCreating(
  source: Source = 'empty',
  importWith = 'import.migrate',
): Promise<void> {
  await openDialog((close) => (
    <CreateWorkspace initial={source} importWith={importWith} close={close} />
  ));
}
