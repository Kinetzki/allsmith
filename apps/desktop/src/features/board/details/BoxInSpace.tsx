import { BoxFacts } from "../../../shared/boxes/BoxFacts";
import { useBoxOf } from "../../../shared/boxes/useBoxes";
import type { FootprintId } from "../../../shared/contract";
import { useIsInSpace } from "../look/look";
import { footprintOf } from "../model/lookup";
import type { OpenBoard } from "../model/open";

interface BoxInSpaceProps {
  open: OpenBoard;
  /** As the picture calls it. */
  item: string;
  footprint: FootprintId | null;
}

/** Why a box stands in for something on the board, as long as it is seen in 3D. */
export const BoxInSpace = (props: BoxInSpaceProps) => useIsInSpace(props.open.board.id) && <Box {...props} />;

function Box({ open: { project, board }, item, footprint }: BoxInSpaceProps) {
  const box = useBoxOf({ type: "board", id: board.id }, item, null);
  return <BoxFacts project={project} box={box} footprint={footprintOf(project, footprint)} />;
}
