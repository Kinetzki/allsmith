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
  measures.volume = volume_of(shape.get());
  Bnd_Box box;
  BRepBndLib::AddOptimal(shape.get(), box, false, false);
  measures.bounds_min = from_xyz(box.CornerMin().XYZ());
  measures.bounds_max = from_xyz(box.CornerMax().XYZ());
  return measures;
}

} // namespace allsmith
