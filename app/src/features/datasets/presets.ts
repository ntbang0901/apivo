import { t } from '@/i18n';

/** Ready-made column sets, to generate at once without knowing the syntax. */
export const presets = () => [
  {
    name: 'customers',
    title: t('Customers'),
    columns: [
      { name: 'id', value: 'C{{$row}}' },
      { name: 'name', value: '{{$randomFullName}}' },
      { name: 'email', value: '{{$randomExampleEmail}}' },
      { name: 'city', value: '{{$randomCity}}' },
      { name: 'phone', value: '{{$randomPhoneNumber}}' },
      { name: 'points', value: '{{$randomInt}}' },
    ],
  },
  {
    name: 'orders',
    title: t('Orders'),
    columns: [
      { name: 'id', value: 'O{{$row}}' },
      { name: 'customer_id', value: 'C{{$randomInt}}' },
      { name: 'product', value: '{{$randomProduct}}' },
      { name: 'amount', value: '{{$randomPrice}}' },
      { name: 'ordered_at', value: '{{$randomDateRecent}}' },
    ],
  },
  {
    name: 'accounts',
    title: t('Accounts'),
    columns: [
      { name: 'username', value: '{{$randomUserName}}' },
      { name: 'password', value: '{{$randomPassword}}' },
      { name: 'email', value: '{{$randomExampleEmail}}' },
      { name: 'active', value: '{{$randomBoolean}}' },
    ],
  },
];
