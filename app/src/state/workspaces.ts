import { create } from 'zustand';
import type { KnownWorkspace, WorkspaceDetails } from '@/engine/api';
import { call } from '@/engine/client';
import { onEngine } from './events';

/** Mọi workspace máy này đã biết, mới mở đứng trước, kể cả những cái đã lưu trữ. */
export const useKnown = create<{ list: KnownWorkspace[] }>(() => ({ list: [] }));

let asked = 0;

export async function loadKnown(): Promise<void> {
  const mine = ++asked;
  const list = await call('workspace.list');
  // Câu trả lời của lần hỏi trước tới sau thì đã cũ.
  if (mine === asked) useKnown.setState({ list });
}

const refresh = () => void loadKnown().catch(() => {});
onEngine('workspacesChanged', refresh);
onEngine('resync', refresh);

/** Những cái đang dùng: có sao đứng trước, rồi tới mới mở. */
export const inUse = (list: KnownWorkspace[]): KnownWorkspace[] =>
  list
    .filter(({ archivedAt }) => archivedAt === null)
    .toSorted((a, b) => Number(b.starred) - Number(a.starred));

/** Số liệu bên trong từng workspace. Phải đọc cả thư mục mới biết nên chỉ hỏi khi có chỗ cần hiện. */
export const useDetails = create<Record<string, WorkspaceDetails>>(() => ({}));

export async function loadDetails(id: string): Promise<void> {
  // Không đọc được thì chỗ hiện số liệu để trống; bản thân danh sách đã nói thư mục có vấn đề gì.
  const details = await call('workspace.details', { id }).catch(() => null);
  if (details) useDetails.setState({ [id]: details });
}

/** Phần cuối của đường dẫn, để hiện khi chỗ hẹp hoặc gợi ý tên. */
export const lastPart = (path: string): string => path.split(/[\\/]/).findLast(Boolean) ?? path;
