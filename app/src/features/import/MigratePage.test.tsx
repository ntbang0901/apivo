import { render, screen } from '@testing-library/react';
import { expect, test } from 'vitest';
import { MigratePage } from './MigratePage';
import { useImport } from './state';

test('only guides apps whose files the engine can read', () => {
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

test('SoapUI and JMeter users are told which file to choose', () => {
  const formats = ['SoapUI', 'JMeter'].map((name) => ({ id: name, name, options: [] }));
  useImport.setState({ formats });
  render(<MigratePage />);
  const soapui = screen.getByRole('region', { name: 'SoapUI' });
  expect(soapui).toHaveTextContent('.xml file');
  expect(soapui).toHaveTextContent('composite');
  expect(screen.getByRole('button', { name: 'Choose the SoapUI files' })).toBeVisible();
  expect(screen.getByRole('button', { name: 'Choose the SoapUI folder' })).toBeVisible();
  expect(screen.getByRole('region', { name: 'JMeter' })).toHaveTextContent('.jmx file');
  expect(screen.getByRole('button', { name: 'Choose the JMeter files' })).toBeVisible();
});
