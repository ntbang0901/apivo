/**
 * Những việc với biến mà phần soạn chữ mời làm nhưng tính năng khác lo. Phần soạn chữ không được
 * biết tới tính năng nào, nên tính năng tự ghi tên mình vào đây.
 */
export interface VariableTools {
  /** Mở nơi khai báo, đúng dòng của biến. */
  open: (scope: string, name: string) => unknown;
  rename: (scope: string, name: string) => unknown;
  findUses: (scope: string, name: string) => unknown;
}

let tools: Partial<VariableTools> = {};

export const provideTools = (more: Partial<VariableTools>): void => {
  tools = { ...tools, ...more };
};

export const variableTools = (): Partial<VariableTools> => tools;
