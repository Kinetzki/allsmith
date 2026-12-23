#include "history.hxx"

#include <BRepBuilderAPI_Transform.hxx>
#include <BRep_Builder.hxx>
#include <TopoDS_Compound.hxx>

namespace allsmith {

gp_Trsf to_transform(const std::array<double, 12>& m)
{
  gp_Trsf transform;
  transform.SetValues(m[0], m[1], m[2], m[3], m[4], m[5], m[6], m[7], m[8], m[9], m[10], m[11]);
  return transform;
}

Traced transformed(const Shape& shape, const std::array<double, 12>& matrix)
{
  BRepBuilderAPI_Transform move(shape.get(), to_transform(matrix));
  // Moving and turning keep the geometry and only give it another place.
  const bool is_same_geometry = move.Shape().IsPartner(shape.get());
  Traced traced{is_same_geometry ? std::make_shared<Shape>(move.Shape()) : checked_solids(move.Shape()), {}};
  History history(*traced.shape, shape, 0);
  history.follow_faces(move);
  traced.origins = history.take();
  return traced;
}

std::shared_ptr<Shape> compound(rust::Slice<const Operand> parts)
{
  const BRep_Builder builder;
  TopoDS_Compound all;
  builder.MakeCompound(all);
  for (const Operand& part : parts)
    builder.Add(all, part.shape->get());
  return std::make_shared<Shape>(all);
}

} // namespace allsmith
