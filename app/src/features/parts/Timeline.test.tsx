import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { hop } from '../../../tests/report';
import { Timeline } from './Timeline';

const { timings } = hop();

describe('time per phase', () => {
  it('names the longest phase', () => {
    render(<Timeline timings={timings} />);
    expect(screen.getByText(/Slowest: Wait for the server, 50%/)).toBeVisible();
    expect(screen.getByText('TLS handshake')).toBeVisible();
  });

  it('reusing a connection says why the first phases are missing', () => {
    render(<Timeline timings={{ ...timings, dns: null, tcp: null, tls: null }} reused />);
    expect(screen.queryByText('TLS handshake')).not.toBeInTheDocument();
    expect(screen.getByText(/Reused an open connection/)).toBeVisible();
  });

  it('when every phase is too fast none is named', () => {
    const quick = { dns: 0.1, tcp: 0.1, tls: null, send: 0, wait: 0.2, download: 0, total: 0.4 };
    render(<Timeline timings={{ ...timings, ...quick }} />);
    expect(screen.queryByText(/Slowest/)).not.toBeInTheDocument();
  });
});
