import type { ShownModel } from "../../../shared/contract";
import { countSeen } from "../../../shared/model/members";
import { createDocumentMemory } from "../../../shared/state/documentMemory";
import { useSession } from "../../../shared/state/session";

interface Setting {
  isOn: boolean;
  /** How far the parts are apart, from 0 to 1. Kept while the view is off. */
  share: number;
}

export interface ExplodedView {
  /** How far the parts are to be shown apart. Nothing while the assembly is put together. */
  share: number | undefined;
  /** Why there is nothing to pull apart. */
  missing: string | false;
  switchTo(isOn: boolean): void;
  pullTo(share: number): void;
}

const AT_FIRST: Setting = { isOn: false, share: 1 };

const kept = createDocumentMemory<Setting>();

/** How the pane shows an assembly. Nothing else can be pulled apart. */
export function useExplodedView(model: ShownModel | null): ExplodedView | undefined {
  const assembly = model?.type === "assembly" ? model.id : undefined;
  const { isOn, share } = kept.useValue(assembly ?? "") ?? AT_FIRST;
  const keep = kept.useSet();
  const hasTwo = useSession(({ snapshot }) => snapshot !== null && assembly !== undefined && countSeen(snapshot, assembly) > 1);
  if (assembly === undefined) return undefined;
  return {
    share: isOn && hasTwo ? share : undefined,
    missing: !hasTwo && "Needs two parts that can be seen",
    switchTo: (next) => keep(assembly, { isOn: next, share }),
    pullTo: (next) => keep(assembly, { isOn, share: next }),
  };
}
