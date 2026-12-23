#include "history.hxx"

#include <TopExp.hxx>

namespace allsmith {

History::History(const Shape& result, const Shape& input, std::uint32_t operand)
    : result_(result)
{
  next_input(input, operand);
}

void History::next_input(const Shape& input, std::uint32_t operand)
{
  input_ = &input;
  operand_ = operand;
  edge_faces_.Clear();
  vertex_faces_.Clear();
  TopExp::MapShapesAndUniqueAncestors(input.get(), TopAbs_EDGE, TopAbs_FACE, edge_faces_);
  TopExp::MapShapesAndUniqueAncestors(input.get(), TopAbs_VERTEX, TopAbs_FACE, vertex_faces_);
}

void History::add(const TopoDS_Shape& face, Relation relation, int source, Indices around)
{
  const int index = result_.faces().FindIndex(face);
  if (index == 0)
    return;
  origins_.push_back(
    Origin{static_cast<std::uint32_t>(index - 1), relation, operand_, static_cast<std::uint32_t>(source), std::move(around)});
}

void History::add_all(const ShapeList& faces, Relation relation, int source, const Indices& around)
{
  for (const TopoDS_Shape& face : faces)
    add(face, relation, source, around);
}

Indices History::faces_at(const EdgeFaces& map, const TopoDS_Shape& part) const
{
  Indices found;
  if (!map.Contains(part))
    return found;
  for (const TopoDS_Shape& face : map.FindFromKey(part))
    found.push_back(static_cast<std::uint32_t>(input_->faces().FindIndex(face) - 1));
  return found;
}

} // namespace allsmith
