import type { OptionTexts } from '@/features/parts/OptionFields';
import { t } from '@/i18n';

/** Tên của các định dạng, theo `id` mà phần ruột đặt. */
export const FORMATS: Record<string, { name: () => string; about: () => string }> = {
  postman: {
    name: () => 'Postman v2.1',
    about: () => t('Cho Postman, Newman và các app đọc được file của Postman'),
  },
  'postman-dump': {
    name: () => t('Data dump của Postman (ZIP)'),
    about: () => t('Mọi thứ trong một file ZIP, theo cách Postman xuất toàn bộ dữ liệu'),
  },
  s1post: {
    name: () => t('ZIP của s1post'),
    about: () => t('Nhập lại vào s1post không mất gì, trừ giá trị bí mật'),
  },
  http: {
    name: () => t('File .http'),
    about: () => t('Cho JetBrains HTTP Client và VS Code REST Client'),
  },
};

export const optionTexts: OptionTexts = {
  split: {
    title: () => t('Mỗi file .http chứa'),
    values: {
      collection: () => t('Một collection'),
      folder: () => t('Một folder'),
    },
  },
  variables: {
    title: () => t('Biến của collection ghi ở đâu'),
    values: {
      inline: () => t('Đầu mỗi file, dạng @tên'),
      envFile: () => 'http-client.env.json',
    },
  },
};
