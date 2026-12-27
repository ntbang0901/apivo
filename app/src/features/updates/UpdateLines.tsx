import { FlagLine, Group, Line } from '@/features/settings/Line';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { askForUpdate, openUpdate } from './open';
import { canUpdate, useUpdates } from './state';

/** Phần cập nhật trong trang Giới thiệu. */
export function UpdateLines() {
  const { stage, news } = useUpdates();
  if (!canUpdate()) return null;
  return (
    <Group title={t('Cập nhật app')}>
      <Line
        title={
          news
            ? t('Đã có {app} {version}', { version: news.version })
            : stage === 'current'
              ? t('{app} đang là bản mới nhất')
              : t('Tìm bản mới')
        }
        hint={t('Bản mới chỉ được tải và cài khi bạn bấm.')}
      >
        <Button onClick={news ? openUpdate : askForUpdate}>
          {news ? t('Xem có gì mới') : t('Tìm ngay')}
        </Button>
      </Line>
      <FlagLine
        of="checkUpdates"
        hint={t(
          'Hỏi GitHub lúc mở app và mỗi ngày một lần. App chỉ tải một file phiên bản, không gửi gì về bạn hay workspace.',
        )}
      />
    </Group>
  );
}
