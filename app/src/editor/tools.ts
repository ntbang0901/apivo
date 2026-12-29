/**
 * Variable actions the editor offers but another feature performs. The editor must not know any feature, so
 * features register themselves here.
 */
export interface VariableTools {
  /** Picks a value from another request's response. `null` when the user changes their mind. */
  pickResponse: () => Promise<string | null>;
  /** Opens where it is declared, at the variable's row. */
  open: (scope: string, name: string) => unknown;
  /**
   * Asks for a new name and renames it where declared and everywhere used. `to` is prefilled in the field.
   */
  rename: (scope: string, name: string, to?: string) => unknown;
  /** The user just edited the name in the table, so only the declaration has changed. */
  renamed: (scope: string, from: string, to: string) => unknown;
  findUses: (scope: string, name: string) => unknown;
}

let tools: Partial<VariableTools> = {};

export const provideTools = (more: Partial<VariableTools>): void => {
  tools = { ...tools, ...more };
};

export const variableTools = (): Partial<VariableTools> => tools;
