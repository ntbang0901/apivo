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
  expect(screen.getByRole('button', { name: 'Choose the Bruno folder' })).toBeVisible();
});

test('người dùng SoapUI và JMeter được chỉ file cần chọn', () => {
  const formats = ['SoapUI', 'JMeter'].map((name) => ({ id: name, name, options: [] }));
  useImport.setState({ formats });
  render(<MigratePage />);
  const soapui = screen.getByRole('region', { name: 'SoapUI' });
  expect(soapui).toHaveTextContent('file .xml');
  expect(soapui).toHaveTextContent('composite');
  expect(screen.getByRole('button', { name: 'Choose the SoapUI files' })).toBeVisible();
  expect(screen.getByRole('button', { name: 'Choose the SoapUI folder' })).toBeVisible();
  expect(screen.getByRole('region', { name: 'JMeter' })).toHaveTextContent('file .jmx');
  expect(screen.getByRole('button', { name: 'Choose the JMeter files' })).toBeVisible();
});
