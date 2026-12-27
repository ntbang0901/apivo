import { create } from 'zustand';
import { t } from '@/i18n';
import { type AppNews, platform, type UpdateProblem } from '@/platform';

type Stage = 'idle' | 'checking' | 'current' | 'found' | 'loading' | 'ready';

interface State {
  stage: Stage;
  news: AppNews | null;
  /** Phần trăm đã tải. */
  percent: number;
  problem: UpdateProblem | null;
}

export const useUpdates = create<State>(() => ({
  stage: 'idle',
  news: null,
  percent: 0,
  problem: null,
}));

/** Chỉ cửa sổ của hệ điều hành tự thay được mình. Trong trình duyệt thì không có mục nào về cập nhật. */
export const canUpdate = (): boolean => platform.updates !== undefined;

const isProblem = (error: unknown): error is UpdateProblem =>
  typeof error === 'object' && error !== null && 'kind' in error && 'detail' in error;

const problemOf = (error: unknown): UpdateProblem =>
  isProblem(error) ? error : { kind: 'other', detail: String(error) };

export async function checkForUpdate(): Promise<void> {
  const { stage } = useUpdates.getState();
  if (!platform.updates || stage === 'checking' || stage === 'loading') return;
  useUpdates.setState({ stage: 'checking', problem: null });
  try {
    const news = await platform.updates.check();
    useUpdates.setState({ news, stage: news ? (news.ready ? 'ready' : 'found') : 'current' });
  } catch (error) {
    // Hỏi lại không được thì bản đã tìm thấy lần trước vẫn còn đó.
    const back = useUpdates.getState().news ? 'found' : 'idle';
    useUpdates.setState({ stage: back, problem: problemOf(error) });
  }
}

export async function installUpdate(): Promise<void> {
  const { stage } = useUpdates.getState();
  if (!platform.updates || stage !== 'found') return;
  useUpdates.setState({ stage: 'loading', percent: 0, problem: null });
  try {
    await platform.updates.install((percent) => useUpdates.setState({ percent }));
    useUpdates.setState({ stage: 'ready' });
  } catch (error) {
    useUpdates.setState({ stage: 'found', problem: problemOf(error) });
  }
}

export async function restartToUpdate(): Promise<void> {
  try {
    await platform.updates?.restart();
  } catch (error) {
    useUpdates.setState({ problem: problemOf(error) });
  }
}

export function reasonOf({ kind, detail }: UpdateProblem): string {
  switch (kind) {
    case 'offline':
      return t('Không nối được tới nơi phát hành. Xem lại mạng rồi thử lại.');
    case 'untrusted':
      return t('Gói tải về không đúng chữ ký của {app} nên đã bị bỏ, chưa có gì được cài.');
    case 'unsupported':
      return t('Bản này chưa có gói cho máy của bạn.');
    case 'readOnly':
      return t('{app} đang chạy từ chỗ vừa tải về. Kéo nó vào Applications, mở lại rồi cập nhật.');
    case 'denied':
      return t('Chưa được phép ghi vào chỗ đang cài {app}.');
    case 'busy':
      return t('Một cửa sổ khác đang tải bản này.');
    case 'other':
      return detail ? t('Chưa cập nhật được: {detail}', { detail }) : t('Chưa cập nhật được.');
  }
}
