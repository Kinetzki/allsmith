#include "neighborhood.hxx"

#include <BRepAdaptor_Curve.hxx>
#include <BRepAdaptor_Surface.hxx>
#include <BRepGProp.hxx>
#include <BRepTools.hxx>
#include <BndLib_Add3dCurve.hxx>
#include <Bnd_Box.hxx>
#include <GProp_GProps.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Edge.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Wire.hxx>

#include <cmath>

namespace allsmith {

namespace {

gp_Dir forward(const gp_Dir& axis) { return points_backwards(axis) ? axis.Reversed() : axis; }

// The middle of the outline's extent. Unlike the centroid it ignores holes drilled later.
gp_Pnt middle_of_outline(const TopoDS_Face& face, const gp_Pnt& on_plane, const gp_Dir& normal)
{
  gp_Trsf to_plane;
  to_plane.SetTransformation(gp_Ax3(on_plane, normal, stable_x(normal)));
  const TopoDS_Shape outline = BRepTools::OuterWire(face).Moved(TopLoc_Location(to_plane));
  Bnd_Box box;
  for (TopExp_Explorer edges(outline, TopAbs_EDGE); edges.More(); edges.Next())
    BndLib_Add3dCurve::Add(BRepAdaptor_Curve(TopoDS::Edge(edges.Current())), 0.0, box);
  const gp_Pnt low = box.CornerMin(), high = box.CornerMax();
  return gp_Pnt((low.X() + high.X()) / 2, (low.Y() + high.Y()) / 2, 0).Transformed(to_plane.Inverted());
}

gp_Pnt along(const gp_Ax1& axis, double distance)
{
  return axis.Location().Translated(gp_Vec(axis.Direction()) * distance);
}

void describe_surface(const TopoDS_Face& face, FaceData& data)
{
  const BRepAdaptor_Surface surface(face);
  double u1, u2, v1, v2;
  BRepTools::UVBounds(face, u1, u2, v1, v2);
  const double v = (v1 + v2) / 2;
  const auto set = [&](SurfaceType type, const gp_Pnt& origin, const gp_Dir& direction, double radius) {
    data.surface = type;
    data.origin = from_xyz(origin.XYZ());
    data.direction = from_xyz(direction.XYZ());
    data.x_direction = from_xyz(stable_x(direction).XYZ());
    data.radius = radius;
  };
  switch (surface.GetType())
  {
    case GeomAbs_Plane: {
      const gp_Ax3 axes = surface.Plane().Position();
      gp_Dir normal = axes.XDirection().Crossed(axes.YDirection());
      if (face.Orientation() == TopAbs_REVERSED)
        normal.Reverse();
      return set(SurfaceType::Plane, middle_of_outline(face, axes.Location(), normal), normal, 0);
    }
    case GeomAbs_Cylinder: {
      const gp_Cylinder cylinder = surface.Cylinder();
      return set(SurfaceType::Cylinder, along(cylinder.Axis(), v), forward(cylinder.Axis().Direction()), cylinder.Radius());
    }
    case GeomAbs_Cone: {
      const gp_Cone cone = surface.Cone();
      return set(SurfaceType::Cone, along(cone.Axis(), v * std::cos(cone.SemiAngle())), forward(cone.Axis().Direction()), 0);
    }
    case GeomAbs_Sphere: {
      const gp_Sphere sphere = surface.Sphere();
      return set(SurfaceType::Sphere, sphere.Location(), forward(sphere.Position().Direction()), sphere.Radius());
    }
    case GeomAbs_Torus: {
      const gp_Torus torus = surface.Torus();
      return set(SurfaceType::Torus, torus.Location(), forward(torus.Axis().Direction()), torus.MinorRadius());
    }
    default: {
      gp_Pnt middle;
      gp_Vec du, dv;
      surface.D1((u1 + u2) / 2, v, middle, du, dv);
      const gp_Vec normal = du.Crossed(dv);
      const bool has_normal = normal.Magnitude() > gp::Resolution();
      return set(SurfaceType::Other, middle, has_normal ? gp_Dir(normal) : gp_Dir(0, 0, 1), 0);
    }
  }
}

} // namespace

rust::Vec<FaceData> describe_faces(const Shape& shape)
{
  const Neighborhood neighborhood(shape);
  rust::Vec<FaceData> all;
  for (int i = 1; i <= shape.faces().Extent(); ++i)
  {
    // Orientation decides which way is out, and the map keeps the one the face has in its solid.
    const TopoDS_Face& face = TopoDS::Face(shape.faces().FindKey(i));
    FaceData data{};
    describe_surface(face, data);
    GProp_GProps properties;
    BRepGProp::SurfaceProperties(face, properties);
    data.area = properties.Mass();
    for (const std::uint32_t neighbor : neighborhood.across_edges(face))
      if (neighbor != static_cast<std::uint32_t>(i - 1))
        data.neighbors.push_back(neighbor);
    all.push_back(std::move(data));
  }
  return all;
}

} // namespace allsmith
