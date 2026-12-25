"""Draws Gerber files with KiCad's geometry. Knows what KiCad and allsmith write, and stops at anything else.

Reckons in millimetres."""

import math
import re

import pcbnew

# How far a straight side may leave the curve that it stands for.
FLATNESS = 0.0005
MOVE = re.compile(r"^(?:G0?([123]))?(?:X(-?\d+))?(?:Y(-?\d+))?(?:I(-?\d+))?(?:J(-?\d+))?(?:D0?([123]))$")
TERM = re.compile(r"\$\d+|\d+\.?\d*|\.\d+|[-+x/()]")


def calculated(text, values):
    """The arithmetic of aperture macros is that of Python, apart from the sign for multiplication."""
    terms = TERM.findall(text)
    assert "".join(terms) == text, text
    python = {"x": "*"}
    plain = [repr(values.get(int(term[1:]), 0.0)) if term[0] == "$" else python.get(term, term) for term in terms]
    return float(eval("".join(plain), {"__builtins__": {}}))


def pieces(radius):
    """How many sides stand for a circle, an even number."""
    return 2 * math.ceil(math.pi / 2 / math.acos(1 - min(FLATNESS / max(radius, FLATNESS), 0.5)))


def capsule(start, end, diameter):
    """A line with round ends, or a circle."""
    (ax, ay), (bx, by) = start, end
    along, half = math.atan2(by - ay, bx - ax), pieces(diameter / 2) // 2
    around = [(ax, ay, along + math.pi / 2 + math.pi * step / half) for step in range(half + 1)]
    around += [(bx, by, along - math.pi / 2 + math.pi * step / half) for step in range(half + 1)]
    return [(x + diameter / 2 * math.cos(angle), y + diameter / 2 * math.sin(angle)) for x, y, angle in around]


def box(x, y, width, height):
    return [(x + across * width / 2, y + up * height / 2) for across, up in ((-1, -1), (1, -1), (1, 1), (-1, 1))]


def oval(width, height):
    across, up = max(width - height, 0) / 2, max(height - width, 0) / 2
    return capsule((-across, -up), (across, up), min(width, height))


def turned(corners, degrees):
    cos, sin = math.cos(math.radians(degrees)), math.sin(math.radians(degrees))
    return [(x * cos - y * sin, x * sin + y * cos) for x, y in corners]


def macro(lines, arguments):
    """The polygons of an aperture macro."""
    values = dict(enumerate(arguments, 1))
    polygons = []
    for line in lines:
        if line.startswith("$"):
            name, text = line.split("=")
            values[int(name[1:])] = calculated(text, values)
        elif line and not line.startswith("0 "):
            code, exposure, *rest = (calculated(part, values) for part in line.split(","))
            assert exposure == 1, f"{line} takes something away"
            if code == 1:
                diameter, x, y, *angle = rest
                polygons.append(turned(capsule((x, y), (x, y), diameter), sum(angle)))
            elif code == 20:
                width, ax, ay, bx, by, angle = rest
                length = math.hypot(bx - ax, by - ay)
                straight = turned(box(length / 2, 0, length, width), math.degrees(math.atan2(by - ay, bx - ax)))
                polygons.append(turned([(x + ax, y + ay) for x, y in straight], angle))
            elif code == 21:
                width, height, x, y, angle = rest
                polygons.append(turned(box(x, y, width, height), angle))
            elif code == 4:
                _, *places, angle = rest
                polygons.append(turned(list(zip(places[::2], places[1::2]))[:-1], angle))
            else:
                raise ValueError(line)
    return polygons


class Picture:
    """What a file shows, as a surface of KiCad with y pointing up."""

    def __init__(self, text, line_width=None):
        self.surface, self.fresh = pcbnew.SHAPE_POLY_SET(), pcbnew.SHAPE_POLY_SET()
        self.is_dark = True
        self.line_width = line_width
        self.macros, self.apertures = {}, {}
        self.current, self.at, self.mode, self.region = None, (0, 0), 1, None
        # What stands between two percent signs is one command, however many stars it has.
        for block, word in re.findall(r"%([^%]*)%|([^*%]+)\*", re.sub(r"[\r\n]", "", text)):
            if block:
                self.extended(block)
            else:
                self.word(word)
        self.settle()

    def settle(self):
        if self.is_dark:
            self.surface.Append(self.fresh)
            self.surface.Simplify()
        else:
            self.surface.BooleanSubtract(self.fresh)
        self.fresh = pcbnew.SHAPE_POLY_SET()

    def add(self, corners):
        corners = [(round(x * 1e6), round(y * 1e6)) for x, y in corners]
        if sum(ax * by - bx * ay for (ax, ay), (bx, by) in zip(corners, corners[1:] + corners[:1])) < 0:
            corners.reverse()
        self.fresh.NewOutline()
        for x, y in corners:
            self.fresh.Append(x, y)

    def extended(self, block):
        first, *rest = block.rstrip("*").split("*")
        if first.startswith("AM"):
            self.macros[first[2:]] = rest
        elif first.startswith("AD"):
            number, name, arguments = re.match(r"^ADD(\d+)([^,]+)(?:,(.*))?$", first).groups()
            arguments = [float(value) for value in (arguments or "").split("X") if value]
            self.apertures[int(number)] = name, arguments, self.flash(name, arguments)
        elif first in ("LPD", "LPC"):
            self.settle()
            self.is_dark = first == "LPD"
        else:
            assert first[:2] in ("TF", "TA", "TO", "TD") or first in ("FSLAX46Y46", "MOMM"), first

    def word(self, word):
        if word in ("G01", "G02", "G03"):
            self.mode = int(word[2])
        elif word == "G36":
            self.region = []
        elif word == "G37":
            for ring in self.region:
                self.add(ring)
            self.region = None
        elif re.match(r"^D[1-9]\d+$", word):
            self.current = self.apertures[int(word[1:])]
        elif not word.startswith("G04") and word not in ("G75", "G90", "M02"):
            self.operation(*MOVE.match(word).groups())

    def operation(self, mode, x, y, i, j, code):
        self.mode = int(mode or self.mode)
        target = tuple(int(new) / 1e6 if new else old for new, old in zip((x, y), self.at))
        if code == "2" and self.region is not None:
            self.region.append([target])
        elif code == "1":
            path = self.path(target, int(i or 0) / 1e6, int(j or 0) / 1e6)
            if self.region is not None:
                self.region[-1].extend(path[1:])
            else:
                kind, (width, *_), _ = self.current
                assert kind == "C", kind
                for start, end in zip(path, path[1:]):
                    self.add(capsule(start, end, self.line_width or width))
        elif code == "3":
            for polygon in self.current[2]:
                self.add([(x + target[0], y + target[1]) for x, y in polygon])
        self.at = target

    def flash(self, kind, arguments):
        if kind == "C":
            return [capsule((0, 0), (0, 0), *arguments)]
        if kind == "R":
            return [box(0, 0, *arguments)]
        if kind == "O":
            return [oval(*arguments)]
        return macro(self.macros[kind], arguments)

    def path(self, target, i, j):
        """From where it stands to the target, straight or around a middle."""
        if self.mode == 1:
            return [self.at, target]
        cx, cy = self.at[0] + i, self.at[1] + j
        first, last = (math.atan2(y - cy, x - cx) for x, y in (self.at, target))
        sweep = (last - first) % math.tau if self.mode == 3 else -((first - last) % math.tau)
        sweep = sweep or (math.tau if self.mode == 3 else -math.tau)
        radius = math.hypot(i, j)
        count = math.ceil(pieces(radius) * abs(sweep) / math.tau)
        angles = (first + sweep * step / count for step in range(1, count))
        return [self.at, *((cx + radius * math.cos(a), cy + radius * math.sin(a)) for a in angles), target]
