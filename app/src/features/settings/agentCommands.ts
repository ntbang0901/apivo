import { t } from '@/i18n';

export interface AgentCommand {
  agent: string;
  text: string;
  hint?: () => string;
}

const quoted = (program: string): string =>
  /^[\w./-]+$/.test(program) ? program : `'${program.replaceAll("'", `'\\''`)}'`;

/** Indented for pasting into a file, with short lists kept on their line. */
const pretty = (value: unknown): string =>
  JSON.stringify(value, null, 2).replace(
    /\[\s+([^[\]{}]*?)\s+\]/g,
    (_, inside: string) => `[${inside.replace(/,\s*\n\s*/g, ', ')}]`,
  );

/** How each agent is told about the server. `name` is what the agent will call it. */
export function agentCommands(program: string, name: string): AgentCommand[] {
  const run = quoted(program);
  return [
    { agent: 'Claude Code', text: `claude mcp add --scope user ${name} -- ${run} mcp` },
    { agent: 'Codex', text: `codex mcp add ${name} -- ${run} mcp` },
    { agent: 'Gemini CLI', text: `gemini mcp add --scope user ${name} ${run} mcp` },
    { agent: 'OpenCode 2', text: `opencode mcp add ${name} -- ${run} mcp` },
    {
      agent: 'OpenCode 1',
      text: pretty({
        mcp: { [name]: { type: 'local', command: [program, 'mcp'], enabled: true } },
      }),
      hint: () => t('Add this to opencode.jsonc.'),
    },
    {
      agent: t('Other agents'),
      text: pretty({ mcpServers: { [name]: { command: program, args: ['mcp'] } } }),
      hint: () => t('The common configuration format.'),
    },
  ];
}
