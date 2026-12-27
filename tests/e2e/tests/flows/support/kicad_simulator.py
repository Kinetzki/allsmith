"""Runs a circuit in KiCad's own simulator, and writes down what became of the voltage of each net.

Usage: kicad_simulator.py <output.json> <circuit.cir> <behavior>

`behavior` is the simulator's name for the program that the models were made for, such as `ltpsa`.
"""

import ctypes
import json
import os
import sys
from pathlib import Path

import numpy

SAYS = ctypes.CFUNCTYPE(ctypes.c_int, ctypes.c_char_p, ctypes.c_int, ctypes.c_void_p)
ENDS = ctypes.CFUNCTYPE(ctypes.c_int, ctypes.c_int, ctypes.c_bool, ctypes.c_bool, ctypes.c_int, ctypes.c_void_p)


class Vector(ctypes.Structure):
    _fields_ = [
        ("name", ctypes.c_char_p),
        ("kind", ctypes.c_int),
        ("flags", ctypes.c_short),
        ("real", ctypes.POINTER(ctypes.c_double)),
        ("complex", ctypes.POINTER(ctypes.c_double)),
        ("length", ctypes.c_int),
    ]


def main(output, circuit, behavior):
    kicad = Path(sys.executable).parent.parent
    os.add_dll_directory(kicad / "bin")
    ngspice = ctypes.CDLL(str(kicad / "bin" / "ngspice.dll"))
    ngspice.ngGet_Vec_Info.restype = ctypes.POINTER(Vector)
    ngspice.ngSpice_CurPlot.restype = ctypes.c_char_p
    ngspice.ngSpice_AllVecs.restype = ctypes.POINTER(ctypes.c_char_p)

    said = []

    @SAYS
    def says(text, *_):
        said.append(text.decode(errors="replace"))
        print(said[-1], file=sys.stderr)
        return 0

    @ENDS
    def ends(code, *_):
        sys.stderr.flush()
        os._exit(code or 1)

    def command(text):
        if ngspice.ngSpice_Command(text.encode()):
            sys.exit(f"the simulator refuses {text}")

    def values(name):
        vector = ngspice.ngGet_Vec_Info(name).contents
        if vector.real:
            return numpy.ctypeslib.as_array(vector.real, (vector.length,))
        parts = numpy.ctypeslib.as_array(vector.complex, (vector.length, 2))
        return numpy.hypot(parts[:, 0], parts[:, 1])

    ngspice.ngSpice_Init(says, None, ends, None, None, None, None)
    for parts in sorted((kicad / "lib" / "ngspice").glob("*.cm")):
        command(f"codemodel '{parts.as_posix()}'")
    command(f"set ngbehavior={behavior}")
    lines = [line.encode() for line in Path(circuit).read_text(encoding="utf-8").splitlines()]
    if ngspice.ngSpice_Circ((ctypes.c_char_p * (len(lines) + 1))(*lines, None)):
        sys.exit("the simulator refuses the circuit")
    command("run")

    results = ngspice.ngSpice_CurPlot()
    # When it gives up in the middle, it still has the part before that.
    if results == b"const" or any("aborted" in line for line in said):
        sys.exit("the simulator has no result")
    names = []
    for name in ngspice.ngSpice_AllVecs(results):
        if name is None:
            break
        names.append(name)
    # The others are currents and voltages inside of models.
    nets = {name.decode(): values(name) for name in names if not any(mark in name for mark in (b"#", b"."))}
    frequencies = nets.pop("frequency", None)
    times = nets.pop("time", None)
    if frequencies is None:
        found = {name: measured(times, curve) for name, curve in nets.items()}
    else:
        found = {name: curve.tolist() for name, curve in nets.items()}
    result = {"frequencies": [] if frequencies is None else frequencies.tolist(), "nets": found}
    Path(output).write_text(json.dumps(result), encoding="utf-8")


def measured(times, curve):
    """The lowest, highest, average and effective value."""
    if times is None:
        return [curve[0]] * 4
    during = times[-1] - times[0]
    average = numpy.trapezoid(curve, times) / during
    effective = numpy.sqrt(numpy.trapezoid(curve * curve, times) / during)
    return [float(value) for value in (curve.min(), curve.max(), average, effective)]


main(*sys.argv[1:])
