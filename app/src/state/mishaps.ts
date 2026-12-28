import { APP_NAME, shownVersion } from '@/brand/name';
import { call, EngineError, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { copyText } from '@/ui/copy';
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

/** Chép những gì cần để báo lỗi, viết sẵn cho một issue trên GitHub nên luôn bằng tiếng Anh. */
export async function copyDiagnostics(): Promise<void> {
  const { version, system, desktop, log } = await call('app.diagnostics', {});
  const { innerWidth, innerHeight, devicePixelRatio } = window;
  const facts = [
    `- ${APP_NAME}: ${shownVersion(version)}`,
    `- System: ${system}`,
    desktop && `- Desktop: ${desktop}`,
    `- Web view: ${navigator.userAgent}`,
    `- Window: ${innerWidth}x${innerHeight}, scale ${devicePixelRatio}`,
  ];
  const text = `${facts.filter(Boolean).join('\n')}\n\n\`\`\`text\n${log}\n\`\`\`\n`;
  await copyText(
    text,
    t('Diagnostics copied'),
    t(
      'Includes the app version, operating system and app log. Requests, addresses and folders are left out.',
    ),
  );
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
  toast(isReadable ? t("That didn't work") : t('The app ran into an error'), {
    kind: 'error',
    description: isReadable
      ? errorMessage(error)
      : t('What you just did may not have finished. Details are in the app log.'),
    action: { label: t('Show log'), run: showLog },
  });
}
