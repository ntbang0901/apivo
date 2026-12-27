import type {
  GrpcDefinitionView,
  GrpcFieldShape,
  GrpcMethod,
  GrpcResult,
  GrpcShape,
  GrpcValueShape,
} from '@/engine/api';

export const method = (name: string, change: Partial<GrpcMethod> = {}): GrpcMethod => ({
  path: `shop.v1.Orders/${name}`,
  comment: '',
  kind: 'unary',
  input: 'shop.v1.Order',
  output: 'shop.v1.Order',
  deprecated: false,
  ...change,
});

export const definitionView = (change: Partial<GrpcDefinitionView> = {}): GrpcDefinitionView => ({
  address: {
    reading: { tls: false, written: false, reason: 'gọi không TLS, địa chỉ là máy này' },
    variable: null,
    missing: [],
    error: null,
  },
  source: 'server',
  key: 'khóa',
  services: [
    {
      name: 'shop.v1.Orders',
      comment: 'Đơn hàng.',
      methods: [
        method('Create', { comment: 'Tạo đơn.\nGiá tính ở server.' }),
        method('Watch', { kind: 'serverStream', comment: 'Theo dõi đơn.' }),
        method('Chat', { kind: 'bidi' }),
      ],
    },
  ],
  problems: [],
  files: [],
  fetchedAt: Date.now(),
  ...change,
});

export const fieldShape = (
  name: string,
  value: GrpcValueShape,
  change: Partial<GrpcFieldShape> = {},
): GrpcFieldShape => ({
  name,
  jsonName: name.replace(/_(\w)/g, (_, char: string) => char.toUpperCase()),
  number: 1,
  value,
  repeated: false,
  mapKey: null,
  oneof: null,
  comment: '',
  deprecated: false,
  ...change,
});

const text: GrpcValueShape = { kind: 'scalar', type: 'string' };
const count: GrpcValueShape = { kind: 'scalar', type: 'int32' };
const item: GrpcValueShape = { kind: 'message', type: 'shop.v1.Item' };
const state: GrpcValueShape = { kind: 'enum', type: 'shop.v1.State' };

export const orderShape: GrpcShape = {
  root: 'shop.v1.Order',
  messages: [
    {
      name: 'shop.v1.Order',
      comment: '',
      fields: [
        fieldShape('order_id', text, { comment: 'Mã đơn.' }),
        fieldShape('state', state),
        fieldShape('items', item, { repeated: true }),
        fieldShape('labels', text, { mapKey: 'string' }),
        fieldShape('paid', { kind: 'scalar', type: 'bool' }),
      ],
    },
    {
      name: 'shop.v1.Item',
      comment: '',
      fields: [fieldShape('sku', text), fieldShape('quantity', count)],
    },
  ],
  enums: [
    {
      name: 'shop.v1.State',
      comment: '',
      values: [
        { name: 'STATE_UNKNOWN', number: 0, comment: '', deprecated: false },
        { name: 'STATE_NEW', number: 1, comment: 'Vừa tạo.', deprecated: false },
      ],
    },
  ],
};

export const grpcResult = (change: Partial<GrpcResult> = {}): GrpcResult => ({
  kind: 'unary',
  code: 0,
  name: 'OK',
  explain: 'Thành công',
  message: '',
  details: [],
  metadata: [],
  trailers: [],
  sent: 1,
  received: 1,
  sentBytes: 10,
  receivedBytes: 20,
  dropped: 0,
  closedBy: 'server',
  ...change,
});
