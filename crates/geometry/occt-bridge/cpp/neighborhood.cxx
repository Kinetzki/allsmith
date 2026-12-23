#include "neighborhood.hxx"

#include <algorithm>
#include <cmath>

namespace allsmith {

namespace {

constexpr double kAligned = 1e-9;

} // namespace

gp_Dir stable_x(const gp_Dir& direction)
{
  const gp_Dir up(0, 0, 1);
  if (direction.IsParallel(up, kAligned))
    return {1, 0, 0};
  return up.Crossed(direction);
}

bool points_backwards(const gp_Dir& axis)
{
  for (const double part : {axis.Z(), axis.Y(), axis.X()})
    if (std::abs(part) > kAligned)
      return part < 0;
  return false;
}

Neighborhood::Neighborhood(const Shape& shape)
    : shape_(shape)
{
  TopExp::MapShapesAndUniqueAncestors(shape.get(), TopAbs_EDGE, TopAbs_FACE, edges_);
  TopExp::MapShapesAndUniqueAncestors(shape.get(), TopAbs_VERTEX, TopAbs_FACE, vertices_);
  for (const TopoDS_Shape& face : shape.faces())
    for (TopExp_Explorer edges(face, TopAbs_EDGE); edges.More(); edges.Next())
      if (edges.Current().Orientation() == TopAbs_FORWARD)
        left_faces_.Bind(edges.Current(), face);
}

bool Neighborhood::is_left_of(const TopoDS_Shape& face, const TopoDS_Shape& edge) const
{
  const TopoDS_Shape* left = left_faces_.Seek(edge);
  return left != nullptr && left->IsSame(face);
}

std::vector<std::uint32_t> Neighborhood::around(const TopoDS_Shape& shape, TopAbs_ShapeEnum kind, const EdgeFaces& map) const
{
  std::vector<std::uint32_t> found;
  for (TopExp_Explorer parts(shape, kind); parts.More(); parts.Next())
    for (const TopoDS_Shape& face : map.FindFromKey(parts.Current()))
      found.push_back(index(face));
  std::sort(found.begin(), found.end());
  found.erase(std::unique(found.begin(), found.end()), found.end());
  return found;
}

} // namespace allsmith
