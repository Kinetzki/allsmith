#include "history.hxx"

#include <BRepPrimAPI_MakePrism.hxx>
#include <BRepPrimAPI_MakeRevol.hxx>
#include <gp_Ax1.hxx>

#include <cmath>

namespace allsmith {

namespace {

// BRepPrimAPI_MakeRevol leaves out the faces of edges that touch the axis. Its inner algorithm
// knows them.
struct RevolvedEdges
{
  BRepSweep_Revol revolution;

  ShapeList Generated(const TopoDS_Shape& edge)
  {
    ShapeList faces;
    const TopoDS_Shape face = revolution.Shape(edge);
    if (!face.IsNull())
      faces.Append(face);
    return faces;
  }
};

template <typename Sweep, typename Edges>
Traced trace_sweep(Sweep& sweep, Edges& edges, const Shape& profile)
{
  Traced traced{checked_solids(sweep.Shape()), {}};
  History history(*traced.shape, profile, 0);
  history.follow_edges(edges);
  for (int i = 1; i <= profile.faces().Extent(); ++i)
  {
    history.add(sweep.FirstShape(profile.faces().FindKey(i)), Relation::Start, i - 1);
    history.add(sweep.LastShape(profile.faces().FindKey(i)), Relation::End, i - 1);
  }
  traced.origins = history.take();
  return traced;
}

} // namespace

Traced extrude(const Shape& profile, const Point& vector)
{
  BRepPrimAPI_MakePrism prism(profile.get(), gp_Vec(vector[0], vector[1], vector[2]));
  return trace_sweep(prism, prism, profile);
}

Traced revolve(const Shape& profile, const Point& origin, const Point& direction, double degrees)
{
  const gp_Ax1 axis(to_point(origin), to_direction(direction));
  BRepPrimAPI_MakeRevol revolution = degrees >= 360.0
                                       ? BRepPrimAPI_MakeRevol(profile.get(), axis)
                                       : BRepPrimAPI_MakeRevol(profile.get(), axis, degrees * M_PI / 180.0);
  RevolvedEdges edges{revolution.Revol()};
  return trace_sweep(revolution, edges, profile);
}

} // namespace allsmith
