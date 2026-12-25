import { useEffect, useRef, useState } from "react";

import type { LibraryEntry, PartKind } from "../../shared/contract";
import { backend } from "../../shared/ipc/backend";
import { type Failure, toFailure } from "../../shared/ipc/failure";

/** So long after the last key, the user has probably finished typing. */
const PAUSE = 150;

interface Results {
  text: string;
  entries: LibraryEntry[];
  /** How many there are altogether. */
  total: number;
  /** How many pages of them were fetched. */
  pages: number;
}

interface Search extends Results {
  /** Whether they belong to what is wanted now. Otherwise the next ones are on their way. */
  isCurrent: boolean;
  failure: Failure | undefined;
  /** Fetches the next page, if there is one. */
  more(): Promise<void>;
}

const NONE: Results = { text: "", entries: [], total: 0, pages: 0 };

/**
 * Searches the library while the user types. The last answer wins, and until then the old results stay. It is asked
 * again for the same words when `version` is another one.
 */
export function useSearch(kind: PartKind, wanted: string, version = 0): Search {
  const text = wanted.trim();
  const [results, setResults] = useState<Results>();
  const [failure, setFailure] = useState<Failure>();
  const isFirst = useRef(true);
  const isLoading = useRef(false);

  useEffect(() => {
    let isWanted = true;
    const search = async () => {
      try {
        const { entries, total } = await backend.library.search({ kind, text, page: 0 });
        if (!isWanted) return;
        setResults({ text, entries, total, pages: 1 });
        setFailure(undefined);
      } catch (cause) {
        if (isWanted) setFailure(toFailure(cause));
      }
    };
    const timer = setTimeout(() => void search(), isFirst.current ? 0 : PAUSE);
    isFirst.current = false;
    return () => {
      isWanted = false;
      clearTimeout(timer);
    };
  }, [kind, text, version]);

  const more = async () => {
    if (!results || isLoading.current || results.entries.length >= results.total) return;
    isLoading.current = true;
    try {
      const next = await backend.library.search({ kind, text: results.text, page: results.pages });
      const all = { ...results, entries: [...results.entries, ...next.entries], pages: results.pages + 1 };
      setResults((latest) => (latest === results ? all : latest));
    } catch (cause) {
      setFailure(toFailure(cause));
    } finally {
      isLoading.current = false;
    }
  };

  return { ...(results ?? NONE), isCurrent: results?.text === text, failure, more };
}
