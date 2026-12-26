import { t } from '@/i18n';
import { changeSettings, useSettings } from '@/state/settings';
import { Select } from '@/ui/Select';
import { titleOf } from '../catalog';
import { FlagLine, Group, Line } from '../Line';

export function ResponsePage() {
  const response = useSettings((state) => state.response);
  return (
    <>
      <Group title={t('Nội dung')}>
        <Line
          of="response.jsonFirst"
          hint={t('Đổi riêng cho từng request được, bằng nút cạnh tên loại nội dung.')}
        >
          <Select
            label={titleOf('response.jsonFirst')}
            value={response.jsonFirst}
            options={[
              {
                value: false,
                label: t('Theo header'),
                description: t('Header thiếu hoặc rõ ràng là sai thì app nhìn vào nội dung.'),
              },
              {
                value: true,
                label: t('Thử JSON trước'),
                description: t('Đọc được như JSON thì hiện là JSON, dù server khai loại khác.'),
              },
            ]}
            onChange={(jsonFirst) => changeSettings({ response: { ...response, jsonFirst } })}
          />
        </Line>
      </Group>
      <Group title={t('Đường link')}>
        <FlagLine
          of="response.keepLinkHeaders"
          hint={t(
            'Chép header và cách xác thực của request sang request mới, chỉ khi link cùng máy chủ. Link sang máy chủ khác không bao giờ mang theo, vì trong đó có thể có bí mật.',
          )}
        />
      </Group>
    </>
  );
}
