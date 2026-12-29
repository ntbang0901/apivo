import { t } from '@/i18n';

/** Ready-made column sets, to generate at once without knowing the syntax. */
export const presets = () => [
  {
    name: 'khach_hang',
    title: t('Customers'),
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
    title: t('Orders'),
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
    title: t('Accounts'),
    columns: [
      { name: 'ten_dang_nhap', value: '{{$randomUserName}}' },
      { name: 'mat_khau', value: '{{$randomPassword}}' },
      { name: 'email', value: '{{$randomExampleEmail}}' },
      { name: 'hoat_dong', value: '{{$randomBoolean}}' },
    ],
  },
];
