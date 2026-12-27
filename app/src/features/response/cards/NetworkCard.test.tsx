import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import type { ConnectionView } from '@/engine/api';
import { platform } from '@/platform';
import { hop, sendReport } from '../../../../tests/report';
import { NetworkCard } from './NetworkCard';

test('tên bộ mã hóa dài xuống dòng ở dấu gạch dưới, chép vẫn ra nguyên tên', async () => {
  const copy = vi.spyOn(platform, 'copy').mockResolvedValue();
  const cipher = 'TLS_AES_256_GCM_SHA384';
  const connection = {
    local: '127.0.0.1:1',
    remote: '127.0.0.1:443',
    proxy: null,
    reused: false,
    mock: null,
    tls: { version: 'TLSv1.3', cipher, certificates: [], verifyError: null, client: null },
  } as unknown as ConnectionView;
  render(<NetworkCard report={sendReport({ hops: [hop({ connection })] })} onMore={() => {}} />);
  const value = screen.getByRole('button', { name: cipher });
  expect(value.querySelectorAll('wbr')).toHaveLength(4);
  await userEvent.click(value);
  expect(copy).toHaveBeenCalledWith(cipher);
});
