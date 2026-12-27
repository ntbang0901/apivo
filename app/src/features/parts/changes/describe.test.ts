import { beforeEach, describe, expect, it } from 'vitest';
import type { PartChange } from '@/engine/api';
import { useTree } from '@/state/tree';
import { describePart } from './describe';

const part = (extra: Partial<PartChange>): PartChange => ({
  part: 'headers',
  kind: 'changed',
  name: null,
  lines: null,
  ...extra,
});
const told = (extra: Partial<PartChange>) => describePart(part(extra));

describe('mô tả một phần đã đổi', () => {
  beforeEach(() => useTree.setState(useTree.getInitialState(), true));

  it('nói bằng tên người dùng thấy', () => {
    expect(told({ kind: 'added', name: 'X-Trace' })).toBe('Headers: thêm X-Trace');
    expect(told({ part: 'pathParams', kind: 'removed', name: 'ma' })).toBe(
      'Biến trong đường dẫn: bỏ ma',
    );
    expect(told({ part: 'body', name: 'text', lines: 3 })).toBe('Body: đổi 3 dòng');
    expect(told({ part: 'body', name: 'text' })).toBe('Body: đổi nội dung');
    expect(told({ part: 'message', name: 'text' })).toBe('Tin đang soạn: đổi nội dung');
    expect(told({ part: 'auth', kind: 'removed' })).toBe('Xác thực: đã bỏ');
    expect(told({ part: 'x-la' })).toBe('x-la: đã đổi');
  });

  it('cài đặt và script gọi theo tên ở khung soạn, không theo khóa trong file', () => {
    expect(told({ part: 'settings', name: 'timeoutMs' })).toBe('Cài đặt: đổi Chờ tối đa');
    expect(told({ part: 'settings', name: 'disabledTls' })).toBe(
      'Cài đặt: đổi Phiên bản TLS được dùng',
    );
    expect(told({ part: 'settings', name: 'httpVersion' })).toBe('Cài đặt: đổi Phiên bản HTTP');
    expect(told({ part: 'settings', name: 'hiddenHeaders' })).toBe(
      'Cài đặt: đổi Header tự thêm đã tắt',
    );
    expect(told({ part: 'settings', name: 'proxy' })).toBe('Cài đặt: đổi Proxy');
    expect(told({ part: 'settings', name: 'khoaLa' })).toBe('Cài đặt: đổi khoaLa');
    expect(told({ part: 'scripts', kind: 'added', name: 'afterResponse' })).toBe(
      'Scripts: thêm Sau khi nhận',
    );
  });

  it('kết nối WebSocket gọi theo tên ở khung soạn', () => {
    expect(told({ part: 'connection', kind: 'added', name: 'protocols' })).toBe(
      'Kết nối: thêm Subprotocol',
    );
    expect(told({ part: 'connection', name: 'reconnectAttempts' })).toBe(
      'Kết nối: đổi Số lần nối lại khi đứt',
    );
    expect(told({ part: 'connection', name: 'reconnectIntervalMs' })).toBe(
      'Kết nối: đổi Đợi giữa hai lần',
    );
    expect(told({ part: 'connection', name: 'maxMessageMb' })).toBe('Kết nối: đổi Cỡ tin lớn nhất');
  });

  it('mục gRPC gọi theo tên ở khung soạn', () => {
    expect(told({ part: 'metadata', kind: 'added', name: 'x-nguon' })).toBe(
      'Metadata: thêm x-nguon',
    );
    expect(told({ part: 'definition', name: 'importPaths' })).toBe(
      'Định nghĩa gRPC: đổi Đường import',
    );
    expect(told({ part: 'options', kind: 'added', name: 'deadlineMs' })).toBe(
      'Cài đặt lời gọi: thêm Hạn chờ',
    );
    // Khóa con duy nhất của `grpc` ở collection là `definition`, nói ra chỉ lặp lại tên phần.
    expect(told({ part: 'grpc', kind: 'added', name: 'definition' })).toBe(
      'Định nghĩa gRPC: thêm mới',
    );
  });

  it('cài đặt của mock gọi theo tên ở khung soạn', () => {
    expect(told({ part: 'match', kind: 'added', name: 'body' })).toBe(
      'Chọn ví dụ: thêm So cả body',
    );
    expect(told({ part: 'match', name: 'headers' })).toBe('Chọn ví dụ: đổi So cả các header này');
    expect(told({ part: 'match', kind: 'removed', name: 'loose' })).toBe(
      'Chọn ví dụ: bỏ Chấp nhận đường dẫn gõ sai chút ít',
    );
    expect(told({ part: 'scenarios', name: 'hết hàng' })).toBe('Kịch bản: đổi hết hàng');
    expect(told({ part: 'address', name: 'environment' })).toBe('Môi trường trỏ vào mock: đã đổi');
  });

  it('không đưa ID ra màn hình', () => {
    const node = { id: 'e-1', name: 'Chạy thật' } as never;
    useTree.setState({ nodes: { 'e-1': node } });
    expect(told({ part: 'environments', kind: 'added', name: 'e-1' })).toBe(
      'Môi trường đi kèm: thêm Chạy thật',
    );
    expect(told({ part: 'environments', kind: 'removed', name: 'da-xoa' })).toBe(
      'Môi trường đi kèm: đã bỏ',
    );
    expect(told({ part: 'link', name: 'to' })).toBe('Request gốc: đã đổi');
  });
});
