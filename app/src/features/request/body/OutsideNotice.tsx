import type { BodyDoc } from '@/engine/api';
import { t } from '@/i18n';
import { changeSettings, useSettings } from '@/state/settings';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { fileName, isOutside } from './files';
import { useRoot } from './pick';

function filesOf(body: BodyDoc): string[] {
  if (body.type === 'file') return [body.file];
  if (body.type !== 'multipart') return [];
  return body.parts.flatMap(({ enabled, type, files }) =>
    enabled && type === 'file' ? files : [],
  );
}

/** Nhắc trước khi gửi, thay vì để người dùng gặp lỗi rồi mới đi tìm cài đặt. */
export function OutsideNotice({ body }: { body: BodyDoc }) {
  const root = useRoot();
  const allowed = useSettings((settings) => settings.files.allowOutside);
  const outside = filesOf(body).filter((file) => isOutside(file, root));
  if (allowed || !outside.length) return null;
  return (
    <Banner
      kind="warn"
      actions={
        <Button size="sm" onClick={() => changeSettings({ files: { allowOutside: true } })}>
          {t('Cho phép')}
        </Button>
      }
    >
      {t(
        '{files} nằm ngoài thư mục workspace. App chưa được phép đọc file ở ngoài, để collection của người khác không gửi file riêng của bạn đi.',
        { files: outside.map(fileName).join(', ') },
      )}
    </Banner>
  );
}
