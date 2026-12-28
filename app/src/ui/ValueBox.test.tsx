import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { expect, it } from 'vitest';
import { ValueBox } from './ValueBox';

function Held({ start = '', masked = true }: { start?: string; masked?: boolean }) {
  const [value, setValue] = useState(start);
  return (
    <>
      <ValueBox aria-label="value" masked={masked} value={value} onValue={setValue} />
      <output>{JSON.stringify(value)}</output>
    </>
  );
}

const box = () => screen.getByLabelText('value');
const paste = (text: string) => fireEvent.paste(box(), { clipboardData: { getData: () => text } });

it('bí mật một dòng nằm trong ô mật khẩu thật, để hệ điều hành và trình đọc màn hình che nó', async () => {
  render(<Held />);
  await userEvent.type(box(), 'token');
  expect(box()).toHaveAttribute('type', 'password');
  expect(screen.getByRole('status')).toHaveTextContent('"token"');
});

it('dán một khóa nhiều dòng thì giữ đủ dòng, vẫn che, và con trỏ ở lại ô', async () => {
  render(<Held start="ab" />);
  await userEvent.click(box());
  paste('line one\r\nline two\n');
  expect(screen.getByRole('status')).toHaveTextContent('"abline one\\nline two\\n"');
  expect(box().tagName).toBe('TEXTAREA');
  expect(box()).toHaveAttribute('data-masked', 'true');
  expect(box()).toHaveFocus();
});

it('chép một token kèm dấu xuống dòng cuối thì vẫn là ô mật khẩu', () => {
  render(<Held />);
  const wasNotTaken = paste('token\n');
  expect(wasNotTaken).toBe(true);
  expect(box()).toHaveAttribute('type', 'password');
});

it('giá trị nhiều dòng đang che thì không chép ra được', () => {
  render(<Held start={'one\ntwo'} />);
  expect(fireEvent.copy(box())).toBe(false);
  expect(fireEvent.cut(box())).toBe(false);
});

it('giá trị không che thì chép bình thường', () => {
  render(<Held start={'one\ntwo'} masked={false} />);
  expect(fireEvent.copy(box())).toBe(true);
});

it('ô tự nhận focus và chọn hết khi mở thì dán khóa rồi gõ tiếp vẫn không mất khóa', async () => {
  function Opened() {
    const [value, setValue] = useState('');
    return (
      <>
        <ValueBox
          aria-label="value"
          autoFocus
          masked
          value={value}
          onValue={setValue}
          onFocus={({ target }) => target.select()}
        />
        <output>{JSON.stringify(value)}</output>
      </>
    );
  }
  render(<Opened />);
  paste('one\ntwo');
  await userEvent.keyboard('!');
  expect(screen.getByRole('status')).toHaveTextContent('"one\\ntwo!"');
});
