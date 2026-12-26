import { render, screen } from '@testing-library/react';
import { expect, test } from 'vitest';
import { MigratePage } from './MigratePage';
import { useImport } from './state';

test('chỉ hướng dẫn những app mà phần ruột đọc được file', () => {
  const formats = ['Postman', 'Postman data dump', 'Bruno'].map((name) => ({
    id: name,
    name,
    options: [],
  }));
  useImport.setState({ formats });
  render(<MigratePage />);
  expect(screen.getAllByRole('region').map((app) => app.getAttribute('aria-label'))).toEqual([
    'Postman',
    'Bruno',
  ]);
  expect(screen.getByRole('button', { name: 'Chọn thư mục của Bruno' })).toBeVisible();
});
