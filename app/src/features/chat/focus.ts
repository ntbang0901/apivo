/** Whether the user is writing somewhere outside the chat, where moving the keyboard would cut them off. */
export function isWritingElsewhere(): boolean {
  const at = document.activeElement;
  return Boolean(
    at?.closest('input, textarea, [contenteditable="true"]') && !at.matches('[data-chat-input]'),
  );
}
