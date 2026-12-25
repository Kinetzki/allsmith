// The solids of a STEP file with the colours of their faces.
#pragma once

#include <TDocStd_Document.hxx>
#include <TopoDS_Shape.hxx>

#include <array>
#include <cstdint>
#include <unordered_map>
#include <vector>

namespace allsmith {

// Red, green and blue in sRGB.
using Color = std::array<std::uint8_t, 3>;

// Belongs to a shape wherever it is placed.
using Paint = std::unordered_map<const TopoDS_TShape*, Color>;

struct PaintedSolid
{
  TopoDS_Shape shape;
  // For faces that `faces` does not know, because a repair replaced them.
  Color color;
  Paint faces;

  Color color_of(const TopoDS_Shape& face) const;
};

std::vector<PaintedSolid> painted_solids(const occ::handle<TDocStd_Document>& document);

} // namespace allsmith
