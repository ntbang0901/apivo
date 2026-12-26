import type { OptionTexts } from '@/features/parts/OptionFields';
import { t } from '@/i18n';

/** Tên của các lựa chọn khi nhập, theo `id` trong `options()` của từng định dạng. */
export const optionTexts: OptionTexts = {
  names: {
    title: () => t('Tên request lấy từ'),
    values: {
      summary: () => t('Câu tóm tắt'),
      operationId: () => 'operationId',
      address: () => t('Địa chỉ'),
    },
  },
  folders: {
    title: () => t('Chia folder'),
    values: {
      tags: () => t('Theo tag'),
      paths: () => t('Theo địa chỉ'),
      none: () => t('Không chia'),
    },
  },
  samples: {
    title: () => t('Dữ liệu điền sẵn'),
    values: {
      examples: () => t('Giá trị ví dụ'),
      types: () => t('Tên kiểu, như {sample}', { sample: '<string>' }),
    },
  },
  optionalParams: {
    title: () => t('Bật sẵn tham số không bắt buộc'),
    hint: () => t('Tắt thì chúng vẫn nằm trong bảng, chỉ chưa gửi đi'),
  },
  deprecated: {
    title: () => t('Lấy cả request đã ngừng dùng'),
    hint: () => t('Tên có thêm chữ {word}', { word: '(deprecated)' }),
  },
  examples: {
    title: () => t('Tạo ví dụ từ các response trong đặc tả'),
  },
  apiOnly: {
    title: () => t('Chỉ lấy lời gọi API'),
    hint: () => t('Bỏ ảnh, CSS, font và script của trang'),
  },
  groupBy: {
    title: () => t('Chia folder'),
    values: {
      host: () => t('Theo máy chủ'),
      page: () => t('Theo trang'),
    },
  },
  responses: {
    title: () => t('Giữ response làm ví dụ'),
  },
  soapVersion: {
    title: () => t('Phiên bản SOAP'),
    hint: () => t('Dùng khi service khai cả hai phiên bản'),
    values: {
      '1.1': () => 'SOAP 1.1',
      '1.2': () => 'SOAP 1.2',
    },
  },
  optionalElements: {
    title: () => t('Điền cả phần tử không bắt buộc'),
    hint: () => t('Tắt thì phong bì mẫu chỉ có phần tử bắt buộc'),
  },
};
