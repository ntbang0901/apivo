import { SettingsEditor } from '@/features/parts/SettingsEditor';
import { t } from '@/i18n';
import { changeSettings, useSettings } from '@/state/settings';
import { NumberField, TextField } from '@/ui/TextField';
import { FlagLine, Group, Line } from '../Line';

export function SendPage() {
  const settings = useSettings();
  return (
    <>
      <p>
        {t(
          'Áp dụng cho mọi request, trừ khi collection, folder hoặc chính request đó đặt khác đi.',
        )}
      </p>
      <SettingsEditor settings={settings.send} onChange={(send) => changeSettings({ send })} />
      <Group title={t('Header tự thêm')}>
        <FlagLine of="sendNoCache" hint={t('Để server và proxy không trả lại bản đã lưu.')} />
        <Line
          of="requestIdHeader"
          hint={t(
            'Tên header mang mã này, để tìm lần gửi trong log của server. Trống là không gửi.',
          )}
        >
          <TextField
            label={t('Mã riêng cho mỗi lần gửi')}
            showLabel={false}
            mono
            value={settings.requestIdHeader}
            placeholder="X-Request-Id"
            onChange={(requestIdHeader) => changeSettings({ requestIdHeader })}
          />
        </Line>
      </Group>
      <Group title={t('Giới hạn')}>
        <Line of="maxResponseMb" hint={t('Nhiều hơn thì dừng tải. 0 là không giới hạn.')}>
          <NumberField
            label={t('Response lớn nhất')}
            showLabel={false}
            unit="MB"
            value={settings.maxResponseMb}
            onChange={(size) => changeSettings({ maxResponseMb: size ?? 0 })}
          />
        </Line>
        <Line of="scriptTimeoutMs" hint={t('Quá thì bị dừng. 0 là không giới hạn.')}>
          <NumberField
            label={t('Script chạy lâu nhất')}
            showLabel={false}
            unit="ms"
            value={settings.scriptTimeoutMs}
            onChange={(time) => changeSettings({ scriptTimeoutMs: time ?? 0 })}
          />
        </Line>
      </Group>
      <Group title={t('File')}>
        <FlagLine
          of="files.allowOutside"
          hint={t('Tắt thì collection lấy từ người khác không lén gửi được file riêng của bạn đi.')}
        />
      </Group>
      <Group title="gRPC">
        <FlagLine
          of="grpcReflection"
          hint={t(
            'Gõ xong địa chỉ request gRPC thì hỏi server bật reflection. Tắt thì chỉ hỏi khi bấm Tải lại.',
          )}
        />
      </Group>
    </>
  );
}
