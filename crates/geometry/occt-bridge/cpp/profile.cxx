#include "support.hxx"

#include <BRepBndLib.hxx>
#include <BRepBuilderAPI_MakeFace.hxx>
#include <BRepCheck_Analyzer.hxx>
#include <BRepExtrema_DistShapeShape.hxx>
#include <BRep_Builder.hxx>
#include <BRep_Tool.hxx>
#include <Bnd_Box.hxx>
#include <Geom_BezierCurve.hxx>
#include <Geom_Circle.hxx>
#include <Geom_Line.hxx>
#include <NCollection_Array1.hxx>
#include <Precision.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Compound.hxx>
#include <TopoDS_Edge.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Vertex.hxx>
#include <TopoDS_Wire.hxx>
#include <gp_Ax3.hxx>
#include <gp_Circ.hxx>
#include <gp_Pln.hxx>

#include <algorithm>
#include <cmath>
#include <stdexcept>
#include <vector>

namespace allsmith {

namespace {

// Loops closer than this count as touching. Solved sketches are exact to about 1e-6.
constexpr double kTouching = 1e-5;

class SketchPlane
{
public:
  explicit SketchPlane(const Frame& frame)
      : axes_(to_axes(frame))
  {
  }

  gp_Pnt place(const std::array<double, 2>& p) const
  {
    return axes_.Location().Translated(gp_Vec(axes_.XDirection()) * p[0] + gp_Vec(axes_.YDirection()) * p[1]);
  }

  // A circle whose parameter grows in the direction the segment runs, from `start`.
  gp_Circ circle(const Segment& segment, const gp_Pnt& start) const
  {
    const gp_Dir normal = segment.clockwise ? axes_.Direction().Reversed() : axes_.Direction();
    const gp_Pnt center = place(segment.center);
    return gp_Circ(gp_Ax2(center, normal, gp_Dir(gp_Vec(center, start))), segment.radius);
  }

  gp_Pln plane() const { return gp_Pln(gp_Ax3(axes_)); }

private:
  gp_Ax2 axes_;
};

struct Wire
{
  TopoDS_Wire wire;
  std::vector<TopoDS_Edge> edges;
};

TopoDS_Edge make_edge(const occ::handle<Geom_Curve>& curve, TopoDS_Vertex first, TopoDS_Vertex last, double from, double to)
{
  const BRep_Builder builder;
  TopoDS_Edge edge;
  builder.MakeEdge(edge, curve, Precision::Confusion());
  builder.Add(edge, first.Oriented(TopAbs_FORWARD));
  builder.Add(edge, last.Oriented(TopAbs_REVERSED));
  builder.Range(edge, from, to);
  // The solver leaves tiny gaps between arcs and their ends, which the vertices must cover.
  const auto cover = [&](const TopoDS_Vertex& vertex, double parameter) {
    const double gap = curve->Value(parameter).Distance(BRep_Tool::Pnt(vertex));
    if (gap > kTouching)
      throw std::runtime_error("a curve does not reach its end point");
    builder.UpdateVertex(vertex, gap + Precision::Confusion());
  };
  cover(first, from);
  cover(last, to);
  return edge;
}

TopoDS_Edge make_edge(const SketchPlane& plane, const Segment& segment, const TopoDS_Vertex& first, const TopoDS_Vertex& last)
{
  const gp_Pnt start = BRep_Tool::Pnt(first);
  const gp_Pnt end = BRep_Tool::Pnt(last);
  if (segment.kind == SegmentKind::Line)
  {
    const double length = start.Distance(end);
    return make_edge(new Geom_Line(start, gp_Dir(gp_Vec(start, end))), first, last, 0.0, length);
  }
  if (segment.kind == SegmentKind::Parabola)
  {
    NCollection_Array1<gp_Pnt> poles(1, 3);
    poles.SetValue(1, start);
    poles.SetValue(2, plane.place(segment.center));
    poles.SetValue(3, end);
    return make_edge(new Geom_BezierCurve(poles), first, last, 0.0, 1.0);
  }
  const gp_Circ circle = plane.circle(segment, start);
  if (segment.kind == SegmentKind::Circle)
    return make_edge(new Geom_Circle(circle), first, last, 0.0, 2 * M_PI);
  const gp_Vec to_end(circle.Location(), end);
  double angle = gp_Vec(circle.XAxis().Direction()).AngleWithRef(to_end, gp_Vec(circle.Axis().Direction()));
  if (angle <= 0)
    angle += 2 * M_PI;
  return make_edge(new Geom_Circle(circle), first, last, 0.0, angle);
}

template <typename Segments>
Wire make_wire(const SketchPlane& plane, const Segments& segments)
{
  if (segments.empty())
    throw std::invalid_argument("a loop has no curves");
  const BRep_Builder builder;
  const auto vertex = [&](const std::array<double, 2>& at) {
    TopoDS_Vertex made;
    builder.MakeVertex(made, plane.place(at), Precision::Confusion());
    return made;
  };

  const std::array<double, 2> begin = segments[0].start;
  const std::array<double, 2> finish = segments[segments.size() - 1].end;
  const bool closed = std::hypot(begin[0] - finish[0], begin[1] - finish[1]) < kTouching;
  const TopoDS_Vertex first = vertex(begin);
  TopoDS_Vertex previous = first;

  Wire made;
  builder.MakeWire(made.wire);
  for (std::size_t i = 0; i < segments.size(); ++i)
  {
    const bool is_last = i + 1 == segments.size();
    const TopoDS_Vertex next = is_last && closed ? first : vertex(segments[i].end);
    made.edges.push_back(make_edge(plane, segments[i], previous, next));
    builder.Add(made.wire, made.edges.back());
    previous = next;
  }
  made.wire.Closed(closed);
  return made;
}

struct RegionFace
{
  TopoDS_Face face;
  std::vector<Wire> wires;
};

RegionFace make_region(const SketchPlane& plane, const Region& region)
{
  RegionFace made;
  for (const Loop& loop : region.loops)
  {
    made.wires.push_back(make_wire(plane, loop.segments));
    if (!made.wires.back().wire.Closed())
      throw std::runtime_error("the profile is not closed");
  }
  if (made.wires.empty())
    throw std::invalid_argument("a region has no outline");
  BRepBuilderAPI_MakeFace builder(plane.plane(), made.wires.front().wire);
  for (std::size_t i = 1; i < made.wires.size(); ++i)
    builder.Add(made.wires[i].wire);
  if (!builder.IsDone())
    throw std::runtime_error("the profile does not enclose an area");
  made.face = builder.Face();
  if (!BRepCheck_Analyzer(made.face).IsValid())
    throw std::runtime_error("the profile crosses itself");
  return made;
}

bool touches(const TopoDS_Wire& a, const TopoDS_Wire& b)
{
  Bnd_Box box_a, box_b;
  BRepBndLib::Add(a, box_a);
  BRepBndLib::Add(b, box_b);
  if (box_a.IsOut(box_b))
    return false;
  const BRepExtrema_DistShapeShape distance(a, b);
  return !distance.IsDone() || distance.Value() < kTouching;
}

} // namespace

Profile make_profile(const Frame& frame, rust::Slice<const Region> regions)
{
  const SketchPlane plane(frame);
  const BRep_Builder builder;
  TopoDS_Compound all;
  builder.MakeCompound(all);
  std::vector<RegionFace> made;
  for (const Region& region : regions)
  {
    made.push_back(make_region(plane, region));
    builder.Add(all, made.back().face);
    for (std::size_t other = 0; other + 1 < made.size(); ++other)
      for (const Wire& a : made[other].wires)
        for (const Wire& b : made.back().wires)
          if (touches(a.wire, b.wire))
            throw std::runtime_error("two loops of the profile touch or cross");
  }

  Profile profile{std::make_shared<Shape>(all), {}};
  for (const RegionFace& region : made)
    for (const Wire& wire : region.wires)
      for (const TopoDS_Edge& edge : wire.edges)
        profile.edges.push_back(static_cast<std::uint32_t>(profile.shape->edges().FindIndex(edge) - 1));
  return profile;
}

std::shared_ptr<Shape> make_path(const Frame& frame, rust::Slice<const Segment> segments)
{
  return std::make_shared<Shape>(make_wire(SketchPlane(frame), segments).wire);
}

} // namespace allsmith
