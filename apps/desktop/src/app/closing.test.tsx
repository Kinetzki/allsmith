import { act, fireEvent, screen, within } from "@testing-library/react";
import { emit } from "@tauri-apps/api/event";
import { describe, expect, it } from "vitest";

import { answer, callsOf, choose, dialog, RENAME, shortcut, start, text } from "../../test/support/app";
import { press, submit } from "../../test/support/form";
import { settle } from "../../test/support/open";
import { IDS } from "../dev/sample";
import { apply, session } from "../shared/state/session";
import { workspace } from "../shared/state/workspace";

const closeByTitleBar = async () => {
  await act(() => emit("close-requested"));
  await settle();
};

/** Pressing Cancel in the dialog that the app shows in place of a window that does not respond. */
const stay = async () => {
  await act(() => emit("close-cancelled"));
  await settle();
};

/** What Enter would press. */
const chosen = () => document.activeElement?.textContent;

/** A defect in everything that shows the project's name. */
function breakProjectName(): void {
  const { snapshot } = session.get();
  if (!snapshot) throw new Error("No project is open.");
  const project = Object.defineProperty({ ...snapshot.project }, "name", {
    get() {
      throw new Error("The name cannot be shown.");
    },
  });
  act(() => session.set({ snapshot: { ...snapshot, project } }));
}

describe("T-SHELL-04 closing with unsaved work", () => {
  it("T-SHELL-04 asks to save, discard or cancel", async () => {
    const fake = await start({ isDirty: true });
    await closeByTitleBar();
    expect(dialog().textContent).toContain("Save the changes to Bracket?");
    expect(within(dialog()).getAllByRole("button").map(({ textContent }) => textContent)).toEqual(["Discard", "Cancel", "Save"]);
    expect(callsOf(fake, "window_close", "project_save")).toEqual([]);
  });

  it("T-SHELL-04 starts on Save, so that Enter throws nothing away", async () => {
    await start({ isDirty: true });
    await closeByTitleBar();
    expect(chosen()).toBe("Save");
  });

  it("T-SHELL-04 tells the app for every request that the question is on the screen", async () => {
    const fake = await start({ isDirty: true });
    await closeByTitleBar();
    expect(fake.count("window_is_asking")).toBe(1);
    await closeByTitleBar();
    expect(fake.count("window_is_asking")).toBe(2);
  });

  it("T-SHELL-04 leaves the question to the app when the window cannot show it", async () => {
    const fake = await start({ isDirty: true });
    breakProjectName();
    await closeByTitleBar();
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(fake.count("window_is_asking")).toBe(0);
  });

  it("T-SHELL-04 does not ask again what the user has answered in the app's own dialog", async () => {
    await start({ isDirty: true });
    await closeByTitleBar();
    await stay();
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(text("status")).toContain("Unsaved changes");
  });

  it("T-SHELL-04 leaves any other question open when the user stays", async () => {
    await start({ recovery: "available" });
    await stay();
    expect(dialog().textContent).toContain("Restore unsaved work?");
  });

  it.each([
    ["Cancel", []],
    ["Discard", [["window_close", { discard: true }]]],
    ["Save", [["project_save", {}], ["window_close", { discard: false }]]],
  ])("T-SHELL-04 does what %s says", async (choice, calls) => {
    const fake = await start({ isDirty: true });
    await closeByTitleBar();
    await answer(choice);
    expect(callsOf(fake, "window_close", "project_save")).toEqual(calls);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("T-SHELL-04 stays open and says why when saving fails", async () => {
    const fake = await start({ isDirty: true });
    fake.refuse("project_save", { code: "SAVE_FAILED", message: "the disk is full" });
    await closeByTitleBar();
    await answer("Save");
    expect(callsOf(fake, "window_close")).toEqual([]);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(text("alert")).toContain("The disk is full.");
    expect(text("status")).toContain("Unsaved changes");
  });

  it("T-SHELL-04 says why discarding failed and shows what is still open", async () => {
    const fake = await start({ isDirty: true });
    fake.on("window_close", () => {
      fake.info = null;
      throw { code: "SAVE_FAILED", message: "The unsaved work could not be discarded.", details: null };
    });
    await closeByTitleBar();
    await answer("Discard");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(text("alert")).toContain("The unsaved work could not be discarded.");
    expect(screen.getByRole("heading", { name: "allsmith" })).toBeDefined();
  });

  it("T-SHELL-04 asks about a damaged recovery record before it saves and closes", async () => {
    const fake = await start({ isDirty: true, recovery: "damaged" });
    await answer("Keep it for now");
    await closeByTitleBar();
    await answer("Save");
    expect(dialog().textContent).toContain("Discard the damaged recovery record?");
    expect(chosen()).toBe("Do not save");
    expect(callsOf(fake, "project_recover", "window_close")).toEqual([]);
    await answer("Discard it and save");
    expect(callsOf(fake, "project_recover", "project_save", "window_close")).toEqual([
      ["project_save", {}],
      ["project_recover", { answer: "discard" }],
      ["project_save", {}],
      ["window_close", { discard: false }],
    ]);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("T-SHELL-04 closes nothing when the user keeps the damaged record", async () => {
    const fake = await start({ isDirty: true, recovery: "damaged" });
    await answer("Keep it for now");
    await closeByTitleBar();
    await answer("Save");
    await answer("Do not save");
    expect(callsOf(fake, "project_recover", "window_close")).toEqual([]);
    expect(text("status")).toContain("Unsaved changes");
  });

  it("T-SHELL-04 asks the same before another project replaces this one", async () => {
    const fake = await start({ isDirty: true });
    await shortcut("o");
    await answer("Discard");
    expect(callsOf(fake, "project_open_folder")).toEqual([["project_open_folder", { discard: true }]]);
  });

  it("T-SHELL-04 closes at once when everything is saved", async () => {
    const fake = await start();
    await choose("Exit");
    expect(callsOf(fake, "window_close")).toEqual([["window_close", { discard: false }]]);
  });

  it("T-SHELL-04 asks when only the app knows of unsaved work yet", async () => {
    const fake = await start();
    await closeByTitleBar();
    expect(dialog().textContent).toContain("Save the changes to Bracket?");
    expect(fake.count("window_close")).toBe(0);
  });

  it("T-SHELL-04 asks while a change of the user is still being built", async () => {
    const fake = await start();
    let build = () => {};
    fake.on("change_apply", () => new Promise((resolve) => (build = () => resolve(fake.change("user", [RENAME])))));
    act(() => void apply([RENAME]));
    await choose("Close project");
    expect(dialog().textContent).toContain("Save the changes to Bracket?");
    await answer("Save");
    expect(callsOf(fake, "project_save", "project_close")).toEqual([]);
    build();
    await settle();
    await settle();
    expect(callsOf(fake, "project_save", "project_close")).toEqual([["project_save", {}], ["project_close", { discard: false }]]);
    expect(screen.getByRole("heading", { name: "allsmith" })).toBeDefined();
  });

  it("T-SHELL-04 asks while an agent is still working", async () => {
    const fake = await start();
    await act(() => fake.emit({ type: "transaction_started", actor: "agent", label: "Add holes" }));
    await choose("Exit");
    expect(dialog().textContent).toContain("Save the changes to Bracket?");
    expect(fake.count("window_close")).toBe(0);
  });
});

describe("recovery after a crash", () => {
  it.each([
    ["available", "Restore"],
    ["damaged", "Keep it for now"],
  ] as const)("starts on the answer that loses nothing when a record is %s", async (recovery, name) => {
    await start({ recovery });
    expect(chosen()).toBe(name);
  });

  it("asks again when the browser closes a question that needs an answer", async () => {
    await start({ recovery: "available" });
    // The second Escape in a row closes a dialog without asking the page.
    act(() => screen.getByRole<HTMLDialogElement>("dialog").close());
    await settle();
    expect(dialog().textContent).toContain("Restore unsaved work?");
    expect(chosen()).toBe("Restore");
  });

  it("offers to restore the work and lets nothing else happen first", async () => {
    const fake = await start({ recovery: "available" });
    fireEvent(dialog(), new Event("cancel", { cancelable: true }));
    expect(dialog().textContent).toContain("Restore unsaved work?");
    expect(screen.queryByText("Recovery record damaged")).toBeNull();
    await answer("Restore");
    expect(callsOf(fake, "project_recover")).toEqual([["project_recover", { answer: "restore" }]]);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByText("Recovered")).toBeDefined();
  });

  it("discards the work on request", async () => {
    const fake = await start({ recovery: "available" });
    await answer("Discard it");
    expect(callsOf(fake, "project_recover")).toEqual([["project_recover", { answer: "discard" }]]);
    expect(text("status")).toContain("Saved");
  });

  it("keeps asking when the work turns out to be unreadable", async () => {
    const fake = await start({ recovery: "available" });
    fake.refuse("project_recover", { code: "CORRUPT_FILE", message: "the recovery journal is damaged" });
    await answer("Restore");
    expect(within(dialog()).getByRole("alert").textContent).toBe("The recovery journal is damaged.");
    expect(within(dialog()).getByRole<HTMLButtonElement>("button", { name: "Discard it" }).disabled).toBe(false);
  });

  it("starts on Restore again when restoring failed", async () => {
    const fake = await start({ recovery: "available" });
    fake.on("project_recover", () => {
      // As a browser does with a button that is disabled meanwhile.
      (document.activeElement as HTMLElement).blur();
      throw { code: "CORRUPT_FILE", message: "the recovery journal is damaged", details: null };
    });
    await answer("Restore");
    expect(chosen()).toBe("Restore");
  });

  it("T-SHELL-04 restores the work once the files that it builds on are back", async () => {
    const fake = await start({ recovery: "available" });
    fake.changedOutside = ["project.json"];
    // The app compares with the files as it has read them last.
    fake.on("project_reload", () => {
      fake.changedOutside = [];
      return fake.info;
    });
    await answer("Restore");
    expect(callsOf(fake, "project_recover", "project_reload")).toEqual([
      ["project_recover", { answer: "restore" }],
      ["project_reload", {}],
      ["project_recover", { answer: "restore" }],
    ]);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByText("Recovered")).toBeDefined();
  });

  it("T-SHELL-04 names the changed files and restores over them only after a second answer", async () => {
    const fake = await start({ recovery: "available" });
    fake.changedOutside = ["project.json", "parts/bracket.json"];
    await answer("Restore");
    expect(dialog().textContent).toContain("Restore over newer files?");
    expect(within(dialog()).getAllByRole("listitem").map(({ textContent }) => textContent)).toEqual(fake.changedOutside);
    expect(chosen()).toBe("Go back");

    await answer("Go back");
    expect(dialog().textContent).toContain("Restore unsaved work?");
    expect(chosen()).toBe("Restore");
    await answer("Restore");
    fireEvent(dialog(), new Event("cancel", { cancelable: true }));
    await settle();
    expect(dialog().textContent).toContain("Restore unsaved work?");
    expect([fake.dirty, fake.info?.recovery]).toEqual([false, "available"]);

    await answer("Restore");
    await answer("Restore anyway");
    expect(callsOf(fake, "project_recover").at(-1)).toEqual(["project_recover", { answer: "restore_over_changes" }]);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByText("Recovered")).toBeDefined();
  });

  it("T-SHELL-04 keeps the choice when the work cannot be restored over the changed files", async () => {
    const fake = await start({ recovery: "available" });
    fake.changedOutside = ["project.json"];
    await answer("Restore");
    fake.refuse("project_recover", { code: "CORRUPT_FILE", message: "project.json is damaged" });
    await answer("Restore anyway");
    expect(within(dialog()).getByRole("alert").textContent).toBe("project.json is damaged.");
    await answer("Go back");
    expect(chosen()).toBe("Restore");
  });

  it("T-SHELL-04 gives up the question when nothing is open any more after reading the files again", async () => {
    const fake = await start({ recovery: "available" });
    fake.changedOutside = ["project.json"];
    fake.on("project_reload", () => {
      fake.info = null;
      throw { code: "PROJECT_LOCKED", message: "another program has the project open", details: null };
    });
    await answer("Restore");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(text("alert")).toContain("Another program has the project open.");
    expect(screen.getByRole("button", { name: "Open project…" })).toBeDefined();
  });

  it("never clears a damaged record without being told to", async () => {
    const fake = await start({ recovery: "damaged" });
    expect(dialog().textContent).toContain("Unsaved work cannot be restored");
    await answer("Keep it for now");
    act(() => workspace.set({ task: { type: "edit_feature", feature: IDS.plate } }));
    await submit("Apply");
    expect(text("alert")).toContain("Your work is not protected against a crash and cannot be saved");
    press("Save");
    await settle();
    await answer("Do not save");
    expect(callsOf(fake, "project_recover")).toEqual([]);
    expect(fake.dirty).toBe(true);
  });

  it("still warns when work cannot be protected after the damaged record is gone", async () => {
    const fake = await start({ isDirty: true, recovery: "damaged" });
    fake.isProtecting = false;
    await answer("Discard the record");
    expect(text("alert")).toContain("Your unsaved work could not be written down for recovery after a crash. Save soon.");
  });

  it("warns until the next save when the work of an agent cannot be protected", async () => {
    const fake = await start();
    fake.isProtecting = false;
    await act(async () => void fake.change("agent", [RENAME]));
    expect(text("alert")).toContain("Your unsaved work could not be written down for recovery after a crash. Save soon.");
    await submit("Save");
    expect(text("alert")).not.toContain("could not be written down");
  });

  it("goes on where the user was after a damaged record is discarded", async () => {
    const fake = await start({ recovery: "damaged" });
    await answer("Keep it for now");
    act(() => workspace.set({ document: { type: "assembly", id: IDS.assembly } }));
    press("Recovery record damaged");
    await answer("Discard the record");
    expect(callsOf(fake, "project_recover")).toEqual([["project_recover", { answer: "discard" }]]);
    expect(screen.queryByRole("button", { name: "Recovery record damaged" })).toBeNull();
    expect(workspace.get().document).toEqual({ type: "assembly", id: IDS.assembly });
  });
});

describe("a save after another program changed the files", () => {
  it.each([
    ["Reload and lose my changes", [["project_reload", {}]]],
    ["Keep working", []],
  ])("names the files and does what %s says", async (choice, calls) => {
    const fake = await start({ isDirty: true });
    const details = { files: ["parts/bracket.json"] };
    fake.refuse("project_save", { code: "EXTERNAL_CHANGE_CONFLICT", message: "the project was changed", details });
    await shortcut("s");
    expect(within(dialog()).getByRole("listitem").textContent).toBe("parts/bracket.json");
    expect(chosen()).toBe("Keep working");
    await answer(choice);
    expect(callsOf(fake, "project_reload")).toEqual(calls);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("keeps the work when the files on disk cannot be read", async () => {
    const fake = await start({ isDirty: true });
    fake.refuse("project_save", { code: "EXTERNAL_CHANGE_CONFLICT" });
    fake.refuse("project_reload", { code: "CORRUPT_FILE", message: "parts/bracket.json cannot be read" });
    await shortcut("s");
    await answer("Reload and lose my changes");
    expect(within(dialog()).getByRole("alert").textContent).toBe("parts/bracket.json cannot be read.");
    await answer("Keep working");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(text("status")).toContain("Unsaved changes");
  });

  it("says why nothing is open any more when reading it again fails halfway", async () => {
    const fake = await start({ isDirty: true });
    fake.refuse("project_save", { code: "EXTERNAL_CHANGE_CONFLICT" });
    fake.on("project_reload", () => {
      fake.info = null;
      throw { code: "CORRUPT_FILE", message: "parts/bracket.json cannot be read", details: null };
    });
    await shortcut("s");
    await answer("Reload and lose my changes");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(text("alert")).toContain("parts/bracket.json cannot be read.");
    expect(screen.getByRole("heading", { name: "allsmith" })).toBeDefined();
  });
});
