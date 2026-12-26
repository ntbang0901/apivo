import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import type { CertificateView, ConnectionView } from '@/engine/api';
import { Connection } from './Connection';

const certificate = (extra: Partial<CertificateView> = {}): CertificateView => ({
  subject: 'CN=a.vn',
  issuer: 'CN=CA',
  serial: '01',
  validFrom: 0,
  validTo: 90 * 24 * 3600 * 1000,
  altNames: ['a.vn', '*.a.vn'],
  sha256: 'AB:CD',
  problems: [],
  ...extra,
});
const connection = (extra: Partial<ConnectionView> = {}): ConnectionView => ({
  local: '10.0.0.2:51000',
  remote: '10.0.0.9:443',
  reused: false,
  proxy: null,
  mock: null,
  tls: {
    version: 'TLSv1.3',
    cipher: 'TLS_AES_128_GCM_SHA256',
    alpn: null,
    verifyError: null,
    certificates: [certificate()],
  },
  ...extra,
});

describe('thông tin kết nối', () => {
  it('có đủ hai đầu, TLS và tên chứng chỉ', () => {
    render(<Connection connection={connection()} version="HTTP/2" />);
    for (const text of ['10.0.0.2:51000', '10.0.0.9:443', 'HTTP/2', 'a.vn, *.a.vn']) {
      expect(screen.getByText(text)).toBeInTheDocument();
    }
    expect(screen.queryByRole('img', { name: 'Cảnh báo' })).not.toBeInTheDocument();
  });

  it('chứng chỉ có vấn đề thì mở sẵn và nói từng điều', () => {
    const { tls } = connection();
    const certificates = [certificate({ problems: ['selfSigned', 'expired', 'wrongHost'] })];
    render(
      <Connection
        connection={connection({ tls: tls && { ...tls, certificates } })}
        version="HTTP/1.1"
      />,
    );
    for (const text of [/Tự ký/, /Đã hết hạn/, /Không cấp cho địa chỉ này/]) {
      expect(screen.getByText(text)).toBeVisible();
    }
  });

  it('đi qua proxy thì địa chỉ ở đầu kia là của proxy', () => {
    render(
      <Connection
        connection={connection({ proxy: 'http://p:8080', tls: null })}
        version="HTTP/1.1"
      />,
    );
    expect(screen.getByText('Địa chỉ proxy')).toBeVisible();
    expect(screen.getByText('Không mã hóa')).toBeVisible();
  });
});
