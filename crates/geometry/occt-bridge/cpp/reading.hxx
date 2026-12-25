// What the readers of STEP files share.
#pragma once

#include "bridge.hxx"

#include <STEPControl_Reader.hxx>
#include <TopoDS_Shape.hxx>

#include <cstdint>
#include <memory>

namespace allsmith {

// How many shapes of a file are no solids, or were not understood by the reader.
std::uint32_t count_left_out(const STEPControl_Reader& reader);

// Repairs the solid if it has to. Throws when that is impossible.
std::shared_ptr<Shape> usable_solid(const TopoDS_Shape& raw);

} // namespace allsmith
