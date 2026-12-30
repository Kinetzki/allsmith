#include "support.hxx"

#include <BRepBndLib.hxx>
#include <BRepGProp.hxx>
#include <Bnd_Box.hxx>
#include <GProp_GProps.hxx>

namespace allsmith {

Measures measure(const Shape& shape)
{
  Measures measures{};
  if (shape.faces().IsEmpty())
    return measures;
  GProp_GProps surface;
  BRepGProp::SurfaceProperties(shape.get(), surface);
  measures.area = surface.Mass();
  GProp_GProps solids;
  BRepGProp::VolumeProperties(shape.get(), solids);
  measures.volume = solids.Mass();
  measures.center = from_xyz(solids.CentreOfMass().XYZ());
  Bnd_Box box;
  BRepBndLib::AddOptimal(shape.get(), box, false, false);
  measures.bounds_min = from_xyz(box.CornerMin().XYZ());
  measures.bounds_max = from_xyz(box.CornerMax().XYZ());
  return measures;
}

std::shared_ptr<Shape> face_of(const Shape& shape, std::uint32_t index)
{
  return std::make_shared<Shape>(shape_at(shape.faces(), index));
}

std::shared_ptr<Shape> edge_of(const Shape& shape, std::uint32_t index)
{
  return std::make_shared<Shape>(shape_at(shape.edges(), index));
}

} // namespace allsmith
