#include "neighborhood.hxx"

#include <BRepAdaptor_Surface.hxx>
#include <BRepClass3d_SolidClassifier.hxx>
#include <BRepGProp.hxx>
#include <BRepTools.hxx>
#include <ElCLib.hxx>
#include <GProp_GProps.hxx>
#include <Precision.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Face.hxx>

#include <cmath>
#include <stdexcept>

namespace allsmith {

namespace {

// Faces out of files are not exact to the last digit.
constexpr double kAllAround = 2 * M_PI - 1e-6;

bool looks_inward(const TopoDS_Face& face, const BRepAdaptor_Surface& surface, double u, double v)
{
  gp_Pnt at;
  gp_Vec du, dv;
  surface.D1(u, v, at, du, dv);
  const gp_Ax1 axis = surface.Cylinder().Axis();
  const gp_Vec from_axis(axis.Location(), at);
  // What runs along the axis does not count, because the normal stands on it.
  const bool points_outward = du.Crossed(dv).Dot(from_axis) > 0;
  return points_outward == (face.Orientation() == TopAbs_REVERSED);
}

} // namespace

RoundFace round_face(const Shape& shape, std::uint32_t index)
{
  const TopoDS_Face& face = TopoDS::Face(shape_at(shape.faces(), index));
  const BRepAdaptor_Surface surface(face);
  if (surface.GetType() != GeomAbs_Cylinder)
    throw std::invalid_argument("the face is no cylinder");
  double u1, u2, v1, v2;
  BRepTools::UVBounds(face, u1, u2, v1, v2);
  GProp_GProps properties;
  BRepGProp::SurfaceProperties(face, properties);

  const gp_Cylinder cylinder = surface.Cylinder();
  const gp_Dir axis = cylinder.Axis().Direction();
  const bool is_backwards = points_backwards(axis);
  const gp_Dir along = is_backwards ? axis.Reversed() : axis;
  const gp_Pnt begin = cylinder.Location().Translated(gp_Vec(axis) * (is_backwards ? v2 : v1));

  RoundFace round{};
  round.begin = {from_xyz(begin.XYZ()), from_xyz(stable_x(along).XYZ()), from_xyz(along.XYZ())};
  round.radius = cylinder.Radius();
  round.length = v2 - v1;
  round.is_hole = looks_inward(face, surface, (u1 + u2) / 2, (v1 + v2) / 2);
  const double tube = 2 * M_PI * round.radius * round.length;
  round.is_whole = u2 - u1 > kAllAround && properties.Mass() >= tube / 2;
  return round;
}

bool is_solid_around(const Shape& shape, const Frame& circle, double radius)
{
  constexpr int kPlaces = 8;
  const gp_Ax2 axes = to_axes(circle);
  for (TopExp_Explorer solids(shape.get(), TopAbs_SOLID); solids.More(); solids.Next())
  {
    BRepClass3d_SolidClassifier classifier(solids.Current());
    for (int i = 0; i < kPlaces; ++i)
    {
      classifier.Perform(ElCLib::CircleValue(2 * M_PI * i / kPlaces, axes, radius), Precision::Confusion());
      if (classifier.State() == TopAbs_IN)
        return true;
    }
  }
  return false;
}

} // namespace allsmith
