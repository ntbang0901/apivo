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
    client: null,
  },
  ...extra,
});

describe('thông tin kết nối', () => {
  it('có đủ hai đầu, TLS và tên chứng chỉ', () => {
    render(<Connection connection={connection()} version="HTTP/2" />);
    for (const text of ['10.0.0.2:51000', '10.0.0.9:443', 'HTTP/2', 'a.vn, *.a.vn']) {
      expect(screen.getByText(text)).toBeInTheDocument();
    }
    expect(screen.queryByRole('img', { name: 'Warnings' })).not.toBeInTheDocument();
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
    for (const text of [/Self-signed/, /Expired/, /Not issued for this address/]) {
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
    expect(screen.getByText('Proxy URL')).toBeVisible();
    expect(screen.getByText('Not encrypted')).toBeVisible();
  });
});

it('chứng chỉ client đã gửi hiện cùng những điều đáng ngờ ở nó, thiếu thì nói rõ', () => {
  const own = certificate({ subject: 'CN=may-toi', problems: ['selfSigned', 'expired'] });
  const tls = { ...connection().tls, client: { certificate: own } } as NonNullable<
    ConnectionView['tls']
  >;
  const { rerender } = render(<Connection connection={connection({ tls })} version="HTTP/1.1" />);
  expect(screen.getByText('Client certificate sent')).toBeInTheDocument();
  expect(screen.getAllByText(/Self-signed/).length).toBeGreaterThan(0);
  expect(screen.getAllByText('Expired').length).toBeGreaterThan(0);

  const none = tls && { ...tls, client: { certificate: null } };
  rerender(<Connection connection={connection({ tls: none })} version="HTTP/1.1" />);
  expect(screen.getByText(/no certificate matches this address/)).toBeInTheDocument();
});
