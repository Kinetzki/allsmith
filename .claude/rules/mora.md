<!-- managed by mora; remove with: mora uninstall claude. Changes here are overwritten. -->

# One task per session (mora)

This repository is shared through mora: several people, and several agent sessions each, work in it at the same time. Every session works on one task.

- **One session, one task.** A task is one change whose goal fits in one sentence with no "and".
- **Split before you start.** When a request holds several tasks, split it by component or layer, so each piece has its own files. Name the pieces to the user, do the first, and leave the rest for other agent sessions the user starts. That is how the work runs in parallel.
- **Say what you are on.** When the mora tools are available, call `start_task` with one line on the task before you change files, and again when the task changes (with only a shell: `mora agent task "..."`). Release a task's files with a summary before you start the next task.
- **Subagents read, they don't write.** Use subagents to search, read and review. Never give a file change to a subagent: make it in the main conversation. During a mora session a subagent's edits are blocked.
