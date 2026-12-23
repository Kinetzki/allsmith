#include "support.hxx"

#include <BRepCheck_Analyzer.hxx>
#include <BRepGProp.hxx>
#include <BRepLib.hxx>
#include <BRepTools.hxx>
#include <BRep_Builder.hxx>
#include <BRep_Tool.hxx>
#include <GProp_GProps.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Compound.hxx>
#include <TopoDS_Edge.hxx>
#include <TopoDS_Face.hxx>

#include <cmath>
#include <stdexcept>

namespace allsmith {

namespace {

constexpr double kMinVolume = 1e-9;

ShapeMap visible_edges(const TopoDS_Shape& shape)
{
  EdgeFaces faces;
  TopExp::MapShapesAndUniqueAncestors(shape, TopAbs_EDGE, TopAbs_FACE, faces);
  ShapeMap edges;
  for (int i = 1; i <= faces.Extent(); ++i)
  {
    const TopoDS_Edge& edge = TopoDS::Edge(faces.FindKey(i));
    if (BRep_Tool::Degenerated(edge))
      continue;
    const auto& around = faces.FindFromIndex(i);
    if (around.Extent() == 1 && BRep_Tool::IsClosed(edge, TopoDS::Face(around.First())))
      continue;
    edges.Add(edge);
  }
  return edges;
}

} // namespace

Shape::Shape(const TopoDS_Shape& shape)
    : shape_(shape),
      edges_(visible_edges(shape))
{
  TopExp::MapShapes(shape, TopAbs_FACE, faces_);
}

std::shared_ptr<Shape> solids_of(const TopoDS_Shape& raw)
{
  BRep_Builder builder;
  TopoDS_Compound all;
  builder.MakeCompound(all);
  int count = 0;
  TopoDS_Shape last;
  for (TopExp_Explorer solids(raw, TopAbs_SOLID); solids.More(); solids.Next(), ++count)
  {
    last = solids.Current();
    builder.Add(all, last);
  }
  return std::make_shared<Shape>(count == 1 ? last : TopoDS_Shape(all));
}

int count_solids(const TopoDS_Shape& shape)
{
  int count = 0;
  for (TopExp_Explorer solids(shape, TopAbs_SOLID); solids.More(); solids.Next())
    ++count;
  return count;
}

double volume_of(const TopoDS_Shape& shape)
{
  GProp_GProps properties;
  BRepGProp::VolumeProperties(shape, properties);
  return properties.Mass();
}

std::shared_ptr<Shape> checked_solids(const TopoDS_Shape& raw)
{
  std::shared_ptr<Shape> result = solids_of(raw);
  if (result->faces().IsEmpty())
    throw std::runtime_error("the result is not a solid");
  if (!BRepCheck_Analyzer(result->get()).IsValid())
    throw std::runtime_error("the result is not a valid solid");
  const double volume = volume_of(result->get());
  if (std::abs(volume) < kMinVolume)
    throw std::runtime_error("the result has no volume");
  // Drawings leave out edges marked as smooth, but not every operation marks them.
  BRepLib::EncodeRegularity(result->get(), kSmoothAngle);
  return volume > 0 ? result : std::make_shared<Shape>(result->get().Reversed());
}

std::uint32_t face_count(const Shape& shape) noexcept
{
  return static_cast<std::uint32_t>(shape.faces().Extent());
}

const TopoDS_Shape& shape_at(const ShapeMap& map, std::uint32_t index)
{
  if (index >= static_cast<std::uint32_t>(map.Extent()))
    throw std::out_of_range("a shape index is out of range");
  return map.FindKey(static_cast<int>(index) + 1);
}

} // namespace allsmith
