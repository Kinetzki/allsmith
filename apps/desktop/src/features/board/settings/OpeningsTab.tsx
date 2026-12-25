import type { Openings } from "../../../shared/contract";
import { CheckProperty, LengthProperty, PercentProperty } from "../../../shared/ui";
import { correct } from "../corrections";
import type { OpenBoard } from "../model/open";

/** What is left open in solder mask and solder paste, for pads that do not say so themselves. */
export function OpeningsTab({ project: { units }, board }: OpenBoard) {
  const { openings } = board;
  const [coversFront, coversBack] = openings.covers_vias;
  const set = (changed: Partial<Openings>) =>
    correct(board.id, [{ type: "set_openings", openings: { ...openings, ...changed } }], "Change openings");
  return (
    <div className="bd-settings">
      <fieldset>
        <legend>Solder mask</legend>
        <LengthProperty
          label="Margin"
          units={units}
          value={openings.mask_margin}
          hint="So far the opening reaches beyond each side of a pad."
          send={(mask_margin) => set({ mask_margin })}
        />
        <CheckProperty
          label="Covers vias on the front"
          value={coversFront}
          send={(next) => set({ covers_vias: [next, coversBack] })}
        />
        <CheckProperty
          label="Covers vias on the back"
          value={coversBack}
          send={(next) => set({ covers_vias: [coversFront, next] })}
        />
      </fieldset>
      <fieldset>
        <legend>Solder paste</legend>
        <LengthProperty
          label="Margin"
          units={units}
          value={openings.paste_margin}
          hint="Below zero, less paste is printed than the pad could take."
          send={(paste_margin) => set({ paste_margin })}
        />
        <PercentProperty
          label="Share"
          value={openings.paste_ratio}
          hint="Of the pad's size, added to the margin."
          send={(paste_ratio) => set({ paste_ratio })}
        />
      </fieldset>
    </div>
  );
}
