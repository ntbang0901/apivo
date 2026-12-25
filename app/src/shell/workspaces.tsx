import { openDialog } from '@/ui/dialogs';
import { CreateWorkspace, type Source } from './CreateWorkspace';

export { pickAndOpen } from '@/state/opening';

/** Hộp tạo workspace. `source` là kiểu được chọn sẵn, ví dụ mẫu học thử. */
export async function startCreating(source: Source = 'empty'): Promise<void> {
  await openDialog((close) => <CreateWorkspace initial={source} close={close} />);
}
