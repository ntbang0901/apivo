import { t } from '@/i18n';

/** Bộ cột có sẵn, để sinh được ngay mà chưa cần biết cú pháp. */
export const presets = () => [
  {
    name: 'khach_hang',
    title: t('Khách hàng'),
    columns: [
      { name: 'id', value: 'KH{{$row}}' },
      { name: 'ten', value: '{{$randomFullName}}' },
      { name: 'email', value: '{{$randomExampleEmail}}' },
      { name: 'thanh_pho', value: '{{$randomCity}}' },
      { name: 'dien_thoai', value: '{{$randomPhoneNumber}}' },
      { name: 'diem', value: '{{$randomInt}}' },
    ],
  },
  {
    name: 'don_hang',
    title: t('Đơn hàng'),
    columns: [
      { name: 'ma_don', value: 'DH{{$row}}' },
      { name: 'khach', value: 'KH{{$randomInt}}' },
      { name: 'san_pham', value: '{{$randomProduct}}' },
      { name: 'so_tien', value: '{{$randomPrice}}' },
      { name: 'ngay', value: '{{$randomDateRecent}}' },
    ],
  },
  {
    name: 'tai_khoan',
    title: t('Tài khoản'),
    columns: [
      { name: 'ten_dang_nhap', value: '{{$randomUserName}}' },
      { name: 'mat_khau', value: '{{$randomPassword}}' },
      { name: 'email', value: '{{$randomExampleEmail}}' },
      { name: 'hoat_dong', value: '{{$randomBoolean}}' },
    ],
  },
];
