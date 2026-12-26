import type { FocusedText } from './focused';

/**
 * Những việc với biến mà phần soạn chữ mời làm nhưng tính năng khác lo. Phần soạn chữ không được
 * biết tới tính năng nào, nên tính năng tự ghi tên mình vào đây.
 */
export interface VariableTools {
  /** Cất chữ đang chọn vào một biến rồi dùng biến ở đúng chỗ đó. */
  extract: (field: FocusedText) => unknown;
  /** Chọn một giá trị trong response của request khác. `null` khi người dùng đổi ý. */
  pickResponse: () => Promise<string | null>;
  /** Mở nơi khai báo, đúng dòng của biến. */
  open: (scope: string, name: string) => unknown;
  /** Hỏi tên mới rồi đổi ở nơi khai báo và mọi nơi dùng. `to` là tên gõ sẵn vào ô. */
  rename: (scope: string, name: string, to?: string) => unknown;
  /** Người dùng vừa sửa thẳng tên trong bảng, nên mới chỉ có nơi khai báo đổi. */
  renamed: (scope: string, from: string, to: string) => unknown;
  findUses: (scope: string, name: string) => unknown;
}

let tools: Partial<VariableTools> = {};

export const provideTools = (more: Partial<VariableTools>): void => {
  tools = { ...tools, ...more };
};

export const variableTools = (): Partial<VariableTools> => tools;
