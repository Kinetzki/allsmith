import type { Circuit } from "../../../shared/contract";
import { toFailure } from "../../../shared/ipc/failure";
import { emptyPage } from "../../../shared/model/emptyPage";
import { freeName } from "../../../shared/model/freeName";
import { apply } from "../../../shared/state/session";
import { isOpenDocument } from "../../../shared/state/workspace";
import { tellOverPage } from "../refusals";
import { openPage } from "./openPage";

/** Adds a page as large as the last one, named as the app names those that it adds itself, and opens it. */
export async function addPage({ id, pages }: Circuit): Promise<void> {
  const page = emptyPage(freeName("Page", pages, pages.length + 1), pages.at(-1)?.size);
  try {
    await apply([{ type: "edit_circuit", circuit: id, edits: [{ type: "add_page", page }] }], "Add page");
    if (isOpenDocument(id)) openPage(id, page.id);
  } catch (cause) {
    tellOverPage(id, toFailure(cause));
  }
}
