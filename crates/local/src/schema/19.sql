CREATE TABLE agent_chat (                  -- conversations with an agent, on this machine only
    id TEXT PRIMARY KEY,
    workspace TEXT NOT NULL,
    agent TEXT NOT NULL,                  -- which agent: codex | gemini | opencode
    title TEXT NOT NULL,
    session TEXT NOT NULL,                -- the agent's own id of the conversation
    resumable INTEGER NOT NULL,           -- the agent can open that id again
    folder TEXT NOT NULL,                 -- the code folder; '' for the app's empty one
    updated_at INTEGER NOT NULL,
    removed_at INTEGER                    -- set aside, so removing can be undone
) STRICT, WITHOUT ROWID;
CREATE INDEX agent_chat_by_workspace ON agent_chat (workspace, updated_at DESC);

CREATE TABLE agent_message (
    chat TEXT NOT NULL REFERENCES agent_chat (id) ON DELETE CASCADE,
    seq INTEGER NOT NULL,                 -- place in the conversation
    rev INTEGER NOT NULL,                 -- grows with every change within the chat
    body TEXT NOT NULL,                   -- JSON; known secrets are covered before it is written
    PRIMARY KEY (chat, seq)
) STRICT, WITHOUT ROWID;
