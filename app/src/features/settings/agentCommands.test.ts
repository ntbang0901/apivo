import { expect, it } from 'vitest';
import { agentCommands } from './agentCommands';

it('writes the short command when it is installed, and quotes a full path with spaces', () => {
  const short = agentCommands('tool', 'tool');
  expect(short[0]?.text).toBe('claude mcp add --scope user tool -- tool mcp');
  expect(short[1]?.text).toBe('codex mcp add tool -- tool mcp');
  expect(short[2]?.text).toBe('gemini mcp add --scope user tool tool mcp');

  const path = "/Apps/It's here/tool app";
  const long = agentCommands(path, 'tool');
  expect(long[0]?.text).toBe(
    `claude mcp add --scope user tool -- '/Apps/It'\\''s here/tool app' mcp`,
  );
  expect(JSON.parse(long.at(-1)?.text ?? '')).toEqual({
    mcpServers: { tool: { command: path, args: ['mcp'] } },
  });
});
