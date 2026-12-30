import type { ChatEntry, ChatMessage, ToolLine } from '@/engine/api';

/** One row of the conversation: an entry, or a run of tool calls folded together. */
export type Block =
  | { kind: 'entry'; key: number; entry: ChatEntry }
  | { kind: 'tools'; key: number; calls: ToolLine[] };

export function blocksOf(messages: ChatMessage[]): Block[] {
  const blocks: Block[] = [];
  for (const { seq, entry } of messages) {
    const last = blocks.at(-1);
    if (entry.type !== 'tool') blocks.push({ kind: 'entry', key: seq, entry });
    else if (last?.kind === 'tools') {
      blocks[blocks.length - 1] = { ...last, calls: [...last.calls, entry.call] };
    } else blocks.push({ kind: 'tools', key: seq, calls: [entry.call] });
  }
  return blocks;
}

/** The whole conversation as text, for copying. */
export function asText(messages: ChatMessage[], agent: string): string {
  const lines = messages.flatMap(({ entry }) => {
    switch (entry.type) {
      case 'user':
        return [`> ${entry.text.replaceAll('\n', '\n> ')}`];
      case 'text':
        return [`${agent}: ${entry.text}`];
      case 'tool':
        return [`- ${entry.call.title ?? entry.call.name ?? ''}`];
      default:
        return [];
    }
  });
  return lines.join('\n\n');
}
