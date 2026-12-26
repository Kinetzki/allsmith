import type { ProjectInfo, RecoveryAnswer } from "../shared/contract";
import { backend } from "../shared/ipc/backend";
import { toFailure } from "../shared/ipc/failure";
import { isRouting } from "../shared/model/routing";
import { routing, stopRouting } from "../shared/state/routing";
import { enterProject, leaveProject, recover, save, session } from "../shared/state/session";
import { ask, attempt, closeQuestion, closeQuestionOf, complain, dismissNotice, shell, warn } from "./shell";

const FRAGILE_DRIVE =
  "This project is on a drive with FAT32 or exFAT. A power loss while it is saved can damage its files, so keep a copy on another drive.";

/** What fails can still have closed or replaced the project, so the window then looks again. */
async function inStep(work: () => Promise<void>): Promise<void> {
  try {
    await work();
  } catch (cause) {
    await attempt(syncProject);
    throw cause;
  }
}

/** One project at a time is opened, closed or reloaded. A second try meanwhile does nothing. */
async function switching(work: () => Promise<void>): Promise<void> {
  if (shell.get().isSwitching) return;
  shell.set({ isSwitching: true });
  try {
    await inStep(work);
  } finally {
    shell.set({ isSwitching: false });
    if (isBehindAgent) followAgent();
  }
}

/** An agent has switched as well, while the user did. */
let isBehindAgent = false;
let following: Promise<void> = Promise.resolve();

/** Shows the project that an agent has opened, or read again, or that none is open any more. */
export function followAgent(): void {
  isBehindAgent = shell.get().isSwitching;
  if (isBehindAgent) return;
  following = attempt(() =>
    switching(async () => {
      const project = await backend.project.current();
      dismissNotice();
      shell.set({ failedRecent: null });
      if (project) await enter(project);
      else leaveProject();
    }),
  );
}

/** Resolves when the window shows the project that an agent has switched to. */
export const hasFollowedAgent = (): Promise<void> => following;

const show = (open: () => Promise<ProjectInfo | null>) =>
  switching(async () => {
    const project = await open();
    if (!project) return;
    dismissNotice();
    shell.set({ failedRecent: null });
    await enter(project);
  });

async function enter(project: ProjectInfo): Promise<void> {
  await enterProject(project);
  if (project.recovery !== "none") ask({ type: "recovery" });
  if (project.is_drive_fragile) warn(FRAGILE_DRIVE);
  shell.set({ settings: await backend.settings.get(), agents: await backend.agent.status() });
}

/** Brings the window in line with what the app has open. */
export async function syncProject(): Promise<void> {
  const project = await backend.project.current();
  if (!project) leaveProject();
  else if (project.folder !== session.get().project?.folder) await enter(project);
}

/** Asks first when there is unsaved work, or something that is still being built or routed. */
async function guarded(proceed: (discard: boolean) => Promise<void>): Promise<void> {
  const { snapshot, pending, agentRunning } = session.get();
  const isRouted = isRouting(routing.get().report);
  if (snapshot?.dirty || pending > 0 || agentRunning !== null || isRouted) ask({ type: "unsaved", proceed });
  else await attempt(() => proceed(false));
}

export const createProject = () => guarded((discard) => show(() => backend.project.create(discard)));
export const openProject = () => guarded((discard) => show(() => backend.project.openFolder(discard)));

/** Offered only while no project is open, so there is no work to lose. */
export async function openRecent(folder: string): Promise<void> {
  try {
    await show(() => backend.project.openRecent(folder, false));
  } catch (cause) {
    shell.set({ failedRecent: { folder, failure: toFailure(cause) } });
  }
}

export const forgetRecent = (folder: string) =>
  attempt(async () => shell.set({ settings: await backend.settings.forgetProject(folder), failedRecent: null }));

export const closeProject = () =>
  guarded((discard) =>
    switching(async () => {
      await backend.project.close(discard);
      leaveProject();
      dismissNotice();
    }),
  );

const leave = (discard: boolean) => inStep(async () => void (await backend.window.close(discard)));

export const closeWindow = () => guarded(leave);

/** For the app's own request. It only comes with unsaved work, which may not have reached the window yet. */
export const askBeforeClosing = () => ask({ type: "unsaved", proceed: leave });

/** Goes on with `next` only once the project is saved, which may take an answer from the user. */
export async function saveProject(next?: () => Promise<void>): Promise<void> {
  try {
    // The app lets nobody leave while the router works, and what it has routed is to be saved as well.
    if (next && isRouting(routing.get().report)) await stopRouting();
    await save();
  } catch (cause) {
    const failure = toFailure(cause);
    if (failure.code === "EXTERNAL_CHANGE_CONFLICT") ask({ type: "external_change", files: filesOf(failure.details) });
    else if (failure.code === "RECOVERY_PENDING") ask({ type: "recovery", saveAfter: () => saveProject(next) });
    else complain(failure);
    return;
  }
  dismissNotice();
  if (next) await attempt(next);
}

/**
 * Reads the project from disk again and gives up the unsaved work. When the app refuses, because the
 * files cannot be read, the work and the question about it are still there.
 */
export async function reloadProject(): Promise<void> {
  try {
    await show(backend.project.reload);
  } catch (cause) {
    if (session.get().project) throw cause;
    complain(cause);
  }
  closeQuestionOf("external_change");
}

/** Files that changed since the work was recorded are left for the user to decide about. */
export async function answerRecovery(answer: RecoveryAnswer, saveAfter?: () => Promise<void>): Promise<void> {
  if (answer !== "restore") await recover(answer);
  else if (await restore()) {
    // The app compares with what it read last, and the user may have put the files back since.
    await reloadProject();
    const files = session.get().project && (await restore());
    if (files) return ask({ type: "restore_over_changes", files, saveAfter });
  }
  closeQuestion();
  await saveAfter?.();
}

/** Resolves to the changed files when they keep the work from being restored. */
async function restore(): Promise<string[] | null> {
  try {
    await recover("restore");
    return null;
  } catch (cause) {
    const failure = toFailure(cause);
    if (failure.code !== "EXTERNAL_CHANGE_CONFLICT") throw cause;
    return filesOf(failure.details);
  }
}

function filesOf(details: unknown): string[] {
  if (typeof details !== "object" || details === null || !("files" in details)) return [];
  return Array.isArray(details.files) ? details.files.filter((file) => typeof file === "string") : [];
}
