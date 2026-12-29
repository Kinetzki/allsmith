"""Compares the factory files of allsmith with those of KiCad. Goes on after gerber.py.

Usage: <output.json> <board.kicad_pcb>...

Beside each board lie what factory.py has written, "ours.zip", what allsmith writes for JLCPCB in "order.zip", and in
"shift.json" what leads from our coordinates to those on KiCad's sheet, with y pointing up. In the folder "bare" areas
are empty, so there all copper has to be the same.
The output lists what differs on each board.
"""

import collections
import csv
import io
import json
import pathlib
import sys
import zipfile

import wx

wx.Log.EnableLogging(False)

# A straight piece may be this far away from the curve that it stands for (A126), and both programs round.
TOLERANCE = 5_500
# One part in a hundred of a surface.
ERROR = 0.01
# How wide somebody drew the edge of a board says nothing, and allsmith does not keep it.
EDGE_WIDTH = 0.05


def by_function(files):
    """The texts of the pictures by what they are for."""
    texts = (text for name, text in files.items() if name.endswith(".gbr"))
    return {re.search(r"TF\.FileFunction,([^*]+)", text)[1]: text for text in texts}


def compare_pictures(ours, theirs, shift, is_filled):
    ours, theirs = by_function(ours), by_function(theirs)
    if is_filled:
        yield from (f"{name} is only in one of the packages" for name in ours.keys() ^ theirs.keys())
    for name in ours.keys() & theirs.keys():
        width = EDGE_WIDTH if name.startswith("Profile") else None
        mine, other = Picture(ours[name], width).surface, Picture(theirs[name], width).surface
        mine.Move(pcbnew.VECTOR2I(*shift))
        only = {"allsmith": pcbnew.SHAPE_POLY_SET(), "KiCad": pcbnew.SHAPE_POLY_SET()}
        only["allsmith"].BooleanSubtract(mine, other)
        only["KiCad"].BooleanSubtract(other, mine)
        if is_filled and name.startswith("Copper"):
            apart, surface = sum(rest.Area() for rest in only.values()), other.Area()
            if apart > ERROR * surface:
                yield f"{name}: {apart / 1e12:.4f} of {surface / 1e12:.4f} mm² are not the same"
            continue
        for title, rest in only.items():
            # What is thinner than the tolerance vanishes.
            rest.Inflate(-TOLERANCE // 2, pcbnew.CORNER_STRATEGY_CHAMFER_ALL_CORNERS, 500)
            for index in range(rest.OutlineCount()):
                middle = rest.Outline(index).BBox().Centre()
                yield f"{name}: only {title} has something at {middle.x / 1e6:.4f}, {middle.y / 1e6:.4f}"


def holes(text):
    """Each with its diameter, what it is for and its one or two ends."""
    tools, purpose, tool, start = {}, None, None, None
    for line in text.splitlines():
        if line.startswith("; #@! TA.AperFunction,"):
            purpose = line.split(",", 1)[1]
        elif found := re.match(r"^T(\d+)(?:C([\d.]+))?$", line):
            if found[2]:
                tools[found[1]] = float(found[2]), purpose
            tool = tools.get(found[1])
        elif found := re.match(r"^X(-?[\d.]+)Y(-?[\d.]+)G85X(-?[\d.]+)Y(-?[\d.]+)$", line):
            ends = [float(number) * 1e6 for number in found.groups()]
            yield tool, sorted([tuple(ends[:2]), tuple(ends[2:])])
        elif found := re.match(r"^(G0[01])?X(-?[\d.]+)Y(-?[\d.]+)$", line):
            place = float(found[2]) * 1e6, float(found[3]) * 1e6
            if found[1] == "G00":
                start = place
            else:
                yield tool, sorted([start, place]) if found[1] else [place]


def compare_holes(name, ours, theirs, shift):
    ours = [(tool, [(x + shift[0], y + shift[1]) for x, y in ends]) for tool, ends in holes(ours)]
    for tool, ends in holes(theirs):
        is_same = lambda one: one[0] == tool and len(one[1]) == len(ends) and all(
            math.dist(*pair) <= 1_500 for pair in zip(one[1], ends)
        )
        if partner := next(filter(is_same, ours), None):
            ours.remove(partner)
        else:
            yield f"{name}: only KiCad has a hole of {tool} at {ends}"
    yield from (f"{name}: only allsmith has a hole of {tool} at {ends}" for tool, ends in ours)


def rows(text, shift=(0, 0)):
    """What stands in the placement list, with whole micrometres and thousandths of a degree."""
    _, *found = csv.reader(io.StringIO(text, newline=""))
    for reference, value, package, x, y, angle, side in found:
        x, y = (round((float(place) + move / 1e6) * 1e3) for place, move in zip((x, y), shift))
        yield reference, value, package, x, y, round(float(angle) * 1e3) % 360_000, side


def compare_lists(ours, theirs, shift, board):
    ours_placed = collections.Counter(rows(ours["positions.csv"], shift))
    placed = collections.Counter(rows(theirs["positions.csv"]))
    yield from (f"placement list: only allsmith has {row}" for row in ours_placed - placed)
    yield from (f"placement list: only KiCad has {row}" for row in placed - ours_placed)
    fitted = [one for one in pcbnew.LoadBoard(str(board)).GetFootprints() if not one.IsDNP()]
    wanted = collections.Counter(one.GetReference() for one in fitted if not one.IsExcludedFromBOM())
    listed = collections.Counter(row["Refs"] for row in csv.DictReader(io.StringIO(ours["bom.csv"], newline="")))
    yield from (f"bill of materials: {name} is missing" for name in wanted - listed)
    yield from (f"bill of materials: {name} does not belong there" for name in listed - wanted)


def compare_orders(ours, theirs, shift):
    """JLCPCB knows the layers by the endings, and wants a slot as one line with a G85."""
    pictures = lambda files: ((re.search(r"%TF\.FileFunction,([^*]+)", text), name) for name, text in files.items())
    endings = lambda files: {what[1]: name.rpartition(".")[2] for what, name in pictures(files) if what}
    mine, other = endings(ours), endings(theirs)
    for what in sorted(mine.keys() | other.keys()):
        if mine.get(what) != other.get(what):
            yield f"{what}: {mine.get(what)} instead of {other.get(what)}"
    for name in ("PTH.drl", "NPTH.drl"):
        yield from compare_holes(name, ours[name], theirs[name], shift)
        if (slots := ours[name].count("G85")) != (wanted := theirs[name].count("G85")):
            yield f"{name}: {slots} slots instead of {wanted}"


def job(text):
    """What a job file says of the board, apart from its size, which comes on its own."""
    found = json.loads(text)
    specs = found["GeneralSpecs"]
    # KiCad has other names in this file for what its own pictures call Paste, Soldermask and Profile,NP.
    names = {"SolderPaste": "Paste", "SolderMask": "Soldermask"}
    plain = lambda what: "Profile,NP" if what == "Profile" else ",".join(names.get(part, part) for part in what.split(","))
    pictures = [file for file in found["FilesAttributes"] if file["Path"].endswith(".gbr")]
    facts = {
        "layers": specs["LayerNumber"],
        "thickness": round(specs["BoardThickness"], 4),
        # A user of KiCad can give the layers names of their own.
        "copper": [layer["Thickness"] for layer in found["MaterialStackup"] if layer["Type"] == "Copper"],
        "pictures": sorted((plain(file["FileFunction"]), file["FilePolarity"]) for file in pictures),
    }
    return facts, (specs["Size"]["X"], specs["Size"]["Y"])


def compare_jobs(ours, theirs, board):
    (mine, size), (other, around) = (job(files["job.gbrjob"]) for files in (ours, theirs))
    yield from (f"{what}: {mine[what]} instead of {other[what]}" for what in other if mine[what] != other[what])
    # KiCad's size reaches to the outer side of the lines that somebody drew for the edge.
    drawn = [one.GetWidth() for one in pcbnew.LoadBoard(str(board)).GetDrawings() if one.GetLayer() == pcbnew.Edge_Cuts]
    for name, own, wide in zip(("width", "height"), size, around):
        if abs((own - wide) * 1e6 + max(drawn)) > TOLERANCE:
            yield f"{name}: {own} instead of {wide} without the {max(drawn) / 1e6} of the line"


def packages(folder, ours="ours.zip", theirs="kicad"):
    """Files by the end of their names, because each program puts the name of the board in front in its own way."""
    short = lambda name: name if name.endswith(".gbr") else re.split(r"[-/]", name)[-1]
    with zipfile.ZipFile(folder / ours) as archive:
        ours = {short(name): archive.read(name).decode() for name in archive.namelist()}
    theirs = {short(path.name): path.read_text(encoding="utf-8") for path in (folder / theirs).iterdir()}
    return ours, theirs


def compared(board):
    shift = json.loads((board.parent / "shift.json").read_text())
    ours, theirs = packages(board.parent)
    found = [*compare_pictures(ours, theirs, shift, True)]
    found += compare_pictures(*packages(board.parent / "bare"), shift, False)
    for name in ("PTH.drl", "NPTH.drl"):
        found += compare_holes(name, ours[name], theirs[name], shift)
    order = [*compare_orders(*packages(board.parent, "order.zip", "order"), shift)]
    lists = [*compare_lists(ours, theirs, shift, board)]
    return {"pictures": found, "lists": lists, "order": order, "job": [*compare_jobs(ours, theirs, board)]}


if __name__ == "__main__":
    output, *paths = sys.argv[1:]
    with open(output, "w", encoding="utf-8") as file:
        json.dump([compared(pathlib.Path(path)) for path in paths], file)
