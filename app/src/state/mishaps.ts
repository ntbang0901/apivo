import { call, EngineError, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { toast } from '@/ui/toast';
import { useSession } from './session';

/** Quá số này thì lỗi đang tự sinh ra mãi, ghi thêm cũng không biết thêm gì. */
const LIMIT = 40;
/** Một chỗ hỏng hay kéo theo vài lỗi liền nhau, mà người dùng chỉ cần nghe một lần. */
const PAUSE = 5000;

/** Ghi một lỗi vào nhật ký của app. `place` là phần bị hỏng, ví dụ `tab:item`. */
export function report(place: string, error: unknown): void {
  const { name, message, stack = '' } = error instanceof Error ? error : new Error(String(error));
  // Không ghi được thì cũng hết chỗ để báo.
  call('app.report', { place, name, message, stack }).catch(() => {});
}

/** Chỉ cho người dùng file nhật ký, để họ xem hoặc gửi kèm khi báo lỗi. */
export function showLog(): void {
  const { app } = useSession.getState();
  if (app) void platform.reveal(app.logFile);
}

/**
 * Lỗi không nơi nào đón vẫn phải tới tai người dùng, nếu không thì nút vừa bấm chỉ lặng im. Trả về
 * hàm ngừng.
 */
export function watchMishaps(): () => void {
  const seen = new Set<string>();
  let quietUntil = 0;

  const receive = (error: unknown) => {
    const key = String(error);
    if (!seen.has(key) && seen.size < LIMIT) {
      seen.add(key);
      report('window', error);
    }
    if (performance.now() < quietUntil) return;
    quietUntil = performance.now() + PAUSE;
    tell(error);
  };
  const onError = ({ error, message }: ErrorEvent) => {
    // Trình duyệt chỉ báo là nó dời việc đo sang khung hình sau, không có gì hỏng.
    if (!message.startsWith('ResizeObserver loop')) receive(error ?? message);
  };
  const onRejection = ({ reason }: PromiseRejectionEvent) => receive(reason);
  window.addEventListener('error', onError);
  window.addEventListener('unhandledrejection', onRejection);
  return () => {
    window.removeEventListener('error', onError);
    window.removeEventListener('unhandledrejection', onRejection);
  };
}

function tell(error: unknown): void {
  // Lời của phần ruột viết cho người dùng đọc, còn lời của JavaScript thì không.
  const isReadable = error instanceof EngineError;
  toast(isReadable ? t('Việc vừa rồi không xong') : t('App vừa gặp lỗi'), {
    kind: 'error',
    description: isReadable
      ? errorMessage(error)
      : t('Việc bạn vừa làm có thể chưa xong. Chi tiết nằm trong nhật ký của app.'),
    action: { label: t('Hiện nhật ký'), run: showLog },
  });
}
