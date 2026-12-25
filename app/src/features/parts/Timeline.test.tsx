import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { hop } from '../../../tests/report';
import { Timeline } from './Timeline';

const { timings } = hop();

describe('thời gian từng chặng', () => {
  it('nói chặng nào lâu nhất', () => {
    render(<Timeline timings={timings} />);
    expect(screen.getByText(/Lâu nhất: Chờ server xử lý, 50%/)).toBeVisible();
    expect(screen.getByText('Bắt tay TLS')).toBeVisible();
  });

  it('dùng lại kết nối thì nói rõ vì sao thiếu các chặng đầu', () => {
    render(<Timeline timings={{ ...timings, dns: null, tcp: null, tls: null }} reused />);
    expect(screen.queryByText('Bắt tay TLS')).not.toBeInTheDocument();
    expect(screen.getByText(/Dùng lại kết nối đã mở/)).toBeVisible();
  });

  it('mọi chặng đều quá nhanh thì không gọi tên chặng nào', () => {
    const quick = { dns: 0.1, tcp: 0.1, tls: null, send: 0, wait: 0.2, download: 0, total: 0.4 };
    render(<Timeline timings={{ ...timings, ...quick }} />);
    expect(screen.queryByText(/Lâu nhất/)).not.toBeInTheDocument();
  });
});
