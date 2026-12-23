// Helpers shared by the C++ sources. Nothing here is visible to Rust.
#pragma once

#include "allsmith-occt-bridge/src/ffi.rs.h"
#include "bridge.hxx"

#include <NCollection_IndexedDataMap.hxx>
#include <NCollection_List.hxx>
#include <TopoDS_Shape.hxx>
#include <gp_Ax2.hxx>
#include <gp_Dir.hxx>
#include <gp_Pnt.hxx>
#include <gp_Trsf.hxx>

#include <memory>

namespace allsmith {

using ShapeList = NCollection_List<TopoDS_Shape>;
using EdgeFaces = NCollection_IndexedDataMap<TopoDS_Shape, ShapeList, TopTools_ShapeMapHasher>;

// Faces whose normals differ by less than this many radians where they meet join smoothly.
constexpr double kSmoothAngle = 1e-3;

inline gp_Pnt to_point(const Point& p) { return {p[0], p[1], p[2]}; }
inline gp_Dir to_direction(const Point& d) { return {d[0], d[1], d[2]}; }
// Adding zero turns -0 into 0.
inline Point from_xyz(const gp_XYZ& p) { return {p.X() + 0.0, p.Y() + 0.0, p.Z() + 0.0}; }
inline gp_Ax2 to_axes(const Frame& frame)
{
  return {to_point(frame.origin), to_direction(frame.normal), to_direction(frame.x_direction)};
}
gp_Trsf to_transform(const std::array<double, 12>& matrix);

// Keeps only the solids of `raw`: a single one as it is, several as a compound.
std::shared_ptr<Shape> solids_of(const TopoDS_Shape& raw);

int count_solids(const TopoDS_Shape& shape);

// As `solids_of`, but throws unless the result is valid and encloses a volume.
std::shared_ptr<Shape> checked_solids(const TopoDS_Shape& raw);

double volume_of(const TopoDS_Shape& shape);

// Looks up the 0-based indices that Rust uses.
const TopoDS_Shape& shape_at(const ShapeMap& map, std::uint32_t index);

} // namespace allsmith
