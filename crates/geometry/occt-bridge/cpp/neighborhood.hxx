// Which faces meet where, and the stable frames that faces and edges are described in.
#pragma once

#include "support.hxx"

#include <NCollection_DataMap.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>

#include <cstdint>
#include <vector>

namespace allsmith {

// Depends on the direction alone, so a sketch on a face keeps its axes through rebuilds.
gp_Dir stable_x(const gp_Dir& direction);

// The axis of a round shape has no natural sign, and OCCT's depends on how it was built.
bool points_backwards(const gp_Dir& axis);

class Neighborhood
{
public:
  explicit Neighborhood(const Shape& shape);

  const ShapeList& sides(const TopoDS_Shape& edge) const { return edges_.FindFromKey(edge); }

  // An edge runs forward in the face on its left and backward in the one on its right.
  bool is_left_of(const TopoDS_Shape& face, const TopoDS_Shape& edge) const;

  std::vector<std::uint32_t> across_edges(const TopoDS_Shape& face) const { return around(face, TopAbs_EDGE, edges_); }
  std::vector<std::uint32_t> at_corner(const TopoDS_Shape& vertex) const { return around(vertex, TopAbs_VERTEX, vertices_); }
  std::uint32_t index(const TopoDS_Shape& face) const { return static_cast<std::uint32_t>(shape_.faces().FindIndex(face) - 1); }

private:
  // All faces that share a `kind` of part with `shape`, sorted and without repeats.
  std::vector<std::uint32_t> around(const TopoDS_Shape& shape, TopAbs_ShapeEnum kind, const EdgeFaces& map) const;

  const Shape& shape_;
  EdgeFaces edges_;
  EdgeFaces vertices_;
  NCollection_DataMap<TopoDS_Shape, TopoDS_Shape, TopTools_ShapeMapHasher> left_faces_;
};

} // namespace allsmith
