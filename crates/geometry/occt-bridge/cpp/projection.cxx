#include "support.hxx"

#include <BRepAdaptor_Curve.hxx>
#include <BRepLib.hxx>
#include <BRepTools.hxx>
#include <BRepTools_WireExplorer.hxx>
#include <GCPnts_TangentialDeflection.hxx>
#include <HLRAlgo_EdgeIterator.hxx>
#include <HLRAlgo_EdgeStatus.hxx>
#include <HLRAlgo_PolyAlgo.hxx>
#include <HLRAlgo_Projector.hxx>
#include <HLRBRep_Algo.hxx>
#include <HLRBRep_HLRToShape.hxx>
#include <HLRBRep_PolyAlgo.hxx>
#include <TopExp_Explorer.hxx>
#include <TopLoc_Location.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Edge.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Wire.hxx>

#include <array>
#include <cmath>
#include <vector>

namespace allsmith {

namespace {

using Place = std::array<double, 2>;

constexpr double kAngularStep = 0.1;
// An edge that is shorter on paper is seen from its end.
constexpr double kPoint = 1e-9;

std::vector<gp_Pnt> sample(const TopoDS_Edge& edge, double tolerance)
{
  const BRepAdaptor_Curve curve(edge);
  const GCPnts_TangentialDeflection points(curve, kAngularStep, tolerance);
  std::vector<gp_Pnt> sampled;
  for (int i = 1; i <= points.NbPoints(); ++i)
    sampled.push_back(points.Value(i));
  if (edge.Orientation() == TopAbs_REVERSED)
    return {sampled.rbegin(), sampled.rend()};
  return sampled;
}

void append(Line2& line, const gp_Pnt& point)
{
  line.points.push_back(point.X());
  line.points.push_back(point.Y());
}

void append_edges(TopoDS_Shape edges, double tolerance, rust::Vec<Line2>& lines)
{
  if (edges.IsNull())
    return;
  // Hidden-line removal leaves its edges without 3D curves.
  BRepLib::BuildCurves3d(edges);
  for (TopExp_Explorer explorer(edges, TopAbs_EDGE); explorer.More(); explorer.Next())
  {
    Line2 line;
    for (const gp_Pnt& point : sample(TopoDS::Edge(explorer.Current()), tolerance))
      append(line, point);
    lines.push_back(std::move(line));
  }
}

// Stretches that meet get exactly the same numbers where they do.
Place between(const Place& from, const Place& to, double share)
{
  constexpr double at_end = 1e-9;
  if (share < at_end)
    return from;
  if (share > 1 - at_end)
    return to;
  return {from[0] + (to[0] - from[0]) * share, from[1] + (to[1] - from[1]) * share};
}

} // namespace

// Edges between smoothly joined faces are left out unless they are asked for, as is usual in drawings.
ViewData project(rust::Slice<const Placed> items, const Frame& view, MoreLines more, double tolerance)
{
  const occ::handle<HLRBRep_Algo> algorithm = new HLRBRep_Algo();
  for (const Placed& item : items)
    algorithm->Add(item.shape->get().Moved(TopLoc_Location(to_transform(item.matrix))));
  algorithm->Projector(HLRAlgo_Projector(to_axes(view)));
  algorithm->Update();
  algorithm->Hide();

  HLRBRep_HLRToShape result(algorithm);
  ViewData data{};
  append_edges(result.VCompound(), tolerance, data.visible);
  append_edges(result.OutLineVCompound(), tolerance, data.visible);
  if (more.hidden)
  {
    append_edges(result.HCompound(), tolerance, data.hidden);
    append_edges(result.OutLineHCompound(), tolerance, data.hidden);
  }
  if (more.smooth)
    append_edges(result.Rg1LineVCompound(), tolerance, data.smooth);
  return data;
}

ViewStretches project_meshed(rust::Slice<const Placed> items, const Frame& view, MoreLines more)
{
  const occ::handle<HLRBRep_PolyAlgo> bodies = new HLRBRep_PolyAlgo();
  for (const Placed& item : items)
    bodies->Load(item.shape->get().Moved(TopLoc_Location(to_transform(item.matrix))));
  bodies->Projector(HLRAlgo_Projector(to_axes(view)));
  bodies->Update();

  const gp_Trsf& to_view = bodies->Projector().Transformation();
  const auto place = [&](gp_XYZ point) {
    to_view.Transforms(point);
    return Place{point.X(), point.Y()};
  };
  ViewStretches found{};
  const occ::handle<HLRAlgo_PolyAlgo>& pieces = bodies->Algo();
  for (pieces->InitHide(); pieces->MoreHide(); pieces->NextHide())
  {
    int number = 0;
    bool joins_smoothly = false, joins_flush = false, is_outline = false, crosses_face = false;
    pieces->Show(number, joins_smoothly, joins_flush, is_outline, crosses_face);
    const bool is_smooth = joins_smoothly && !is_outline;
    // To find what hides a piece is what takes the time.
    if (is_smooth && (joins_flush || !more.smooth))
      continue;

    HLRAlgo_EdgeStatus status;
    const HLRAlgo_BiPoint::PointsT& ends =
        pieces->Hide(status, number, joins_smoothly, joins_flush, is_outline, crosses_face);
    const Place from = place(ends.Pnt1), to = place(ends.Pnt2);
    if (std::hypot(to[0] - from[0], to[1] - from[1]) < kPoint)
      continue;
    // Faces and edges are numbered apart from each other.
    const std::uint32_t owner = static_cast<std::uint32_t>(number) * 2 + (crosses_face ? 1 : 0);
    const auto stretch = [&](double start, double end) {
      return Stretch{owner, between(from, to, start), between(from, to, end)};
    };
    HLRAlgo_EdgeIterator parts;
    double start = 0, end = 0;
    float start_tolerance = 0, end_tolerance = 0;
    for (parts.InitVisible(status); parts.MoreVisible(); parts.NextVisible())
    {
      parts.Visible(start, start_tolerance, end, end_tolerance);
      (is_smooth ? found.smooth : found.visible).push_back(stretch(start, end));
    }
    if (is_smooth || !more.hidden)
      continue;
    for (parts.InitHidden(status); parts.MoreHidden(); parts.NextHidden())
    {
      parts.Hidden(start, start_tolerance, end, end_tolerance);
      found.hidden.push_back(stretch(start, end));
    }
  }
  return found;
}

rust::Vec<double> points_along(const Shape& shape, std::uint32_t edge, double tolerance)
{
  // It looks only at the middle of each step, which need not be where the curve is farthest away.
  const std::vector<gp_Pnt> sampled = sample(TopoDS::Edge(shape_at(shape.edges(), edge)), tolerance / 2);
  rust::Vec<double> points;
  for (const gp_Pnt& point : sampled)
    for (const double along : {point.X(), point.Y(), point.Z()})
      points.push_back(along);
  return points;
}

rust::Vec<Line2> outline(const Shape& shape, std::uint32_t index, const Frame& view, double tolerance)
{
  gp_Trsf to_view;
  to_view.SetTransformation(gp_Ax3(to_axes(view)));
  const TopoDS_Face face = TopoDS::Face(shape_at(shape.faces(), index).Moved(TopLoc_Location(to_view)));
  const TopoDS_Wire outer = BRepTools::OuterWire(face);

  const auto trace = [&](const TopoDS_Wire& wire) {
    Line2 loop;
    for (BRepTools_WireExplorer edges(wire, face); edges.More(); edges.Next())
    {
      const std::vector<gp_Pnt> points = sample(edges.Current(), tolerance);
      for (std::size_t i = loop.points.empty() ? 0 : 1; i < points.size(); ++i)
        append(loop, points[i]);
    }
    return loop;
  };

  rust::Vec<Line2> loops;
  loops.push_back(trace(outer));
  for (TopExp_Explorer wires(face, TopAbs_WIRE); wires.More(); wires.Next())
    if (!wires.Current().IsSame(outer))
      loops.push_back(trace(TopoDS::Wire(wires.Current())));
  return loops;
}

} // namespace allsmith
