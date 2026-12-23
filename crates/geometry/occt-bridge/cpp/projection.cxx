#include "support.hxx"

#include <BRepAdaptor_Curve.hxx>
#include <BRepLib.hxx>
#include <BRepTools.hxx>
#include <BRepTools_WireExplorer.hxx>
#include <GCPnts_TangentialDeflection.hxx>
#include <HLRAlgo_Projector.hxx>
#include <HLRBRep_Algo.hxx>
#include <HLRBRep_HLRToShape.hxx>
#include <TopExp_Explorer.hxx>
#include <TopLoc_Location.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Edge.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Wire.hxx>

#include <vector>

namespace allsmith {

namespace {

constexpr double kAngularStep = 0.1;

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

} // namespace

// Edges between smoothly joined faces are left out, as is usual in drawings.
ViewData project(rust::Slice<const Placed> items, const Frame& view, double tolerance)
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
  append_edges(result.HCompound(), tolerance, data.hidden);
  append_edges(result.OutLineHCompound(), tolerance, data.hidden);
  return data;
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
