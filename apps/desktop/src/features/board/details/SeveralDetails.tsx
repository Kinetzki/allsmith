import type { ReactNode } from "react";

import type { OpenBoard } from "../model/open";
import { standingsAmong } from "../model/stands";
import { CopperDetails } from "./CopperDetails";
import { StandFields } from "./StandFields";

/** What can be changed about several things at once: how footprints stand, and the sizes and net of copper. */
export function SeveralDetails({ open, items }: { open: OpenBoard; items: string[] }) {
  const { tracks, vias } = open.board;
  const wanted = new Set(items);
  const standings = standingsAmong(open.board, items);
  const footprints = standings.placements.length + standings.loose.length;
  const copper = {
    tracks: tracks.filter(({ id }) => wanted.has(`track:${id}`)),
    vias: vias.filter(({ id }) => wanted.has(`via:${id}`)),
  };
  const pieces = copper.tracks.length + copper.vias.length;
  return (
    <>
      {footprints > 1 && (
        <Group title={`All ${footprints} footprints`}>
          <div className="fl-form">
            <StandFields open={open} standings={standings} />
          </div>
        </Group>
      )}
      {pieces > 1 && (
        <Group title={`All ${pieces} tracks and vias`}>
          <CopperDetails open={open} {...copper} />
        </Group>
      )}
    </>
  );
}

const Group = ({ title, children }: { title: string; children: ReactNode }) => (
  <div className="fl-details">
    <h3>{title}</h3>
    {children}
  </div>
);
