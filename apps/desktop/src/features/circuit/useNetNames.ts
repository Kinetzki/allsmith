import { useMemo } from "react";

import { netNames } from "../../shared/flat/netNames";
import type { OpenPage } from "./model/open";

/** The nets to offer where the user types a name. */
export const useNetNames = ({ project, circuit }: OpenPage): string[] =>
  useMemo(() => netNames(project, circuit), [project, circuit]);
