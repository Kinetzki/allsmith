#include "history.hxx"

#include <BRepOffsetAPI_ThruSections.hxx>
#include <BRepTools.hxx>
#include <TopExp.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Wire.hxx>

#include <algorithm>
#include <stdexcept>

namespace allsmith {

namespace {

const TopoDS_Face& only_face(const Shape& profile)
{
  if (profile.faces().Extent() != 1)
    throw std::runtime_error("each profile of a loft must be a single region");
  ShapeMap wires;
  TopExp::MapShapes(profile.get(), TopAbs_WIRE, wires);
  if (wires.Extent() != 1)
    throw std::runtime_error("a loft profile cannot have holes");
  return TopoDS::Face(profile.faces().FindKey(1));
}

// A ruled loft has a strip of sides between each two profiles, and OCCT lists those of every
// strip for an edge, strip after strip. Only the strips beside the edge's own profile touch it.
struct StripsBeside
{
  BRepOffsetAPI_ThruSections& sections;
  int profile;
  int strips;

  ShapeList Generated(const TopoDS_Shape& edge)
  {
    const ShapeList all = sections.Generated(edge);
    const int per_strip = std::max(1, all.Extent() / strips);
    ShapeList beside;
    int index = 0;
    for (const TopoDS_Shape& face : all)
    {
      const int strip = index++ / per_strip;
      if (strip == profile || strip == profile - 1)
        beside.Append(face);
    }
    return beside;
  }
};

} // namespace

Traced loft(rust::Slice<const Operand> profiles, bool ruled)
{
  if (profiles.size() < 2)
    throw std::invalid_argument("a loft needs at least two profiles");
  BRepOffsetAPI_ThruSections sections(true, ruled);
  for (const Operand& profile : profiles)
    sections.AddWire(BRepTools::OuterWire(only_face(*profile.shape)));
  sections.Build();
  if (!sections.IsDone())
    throw std::runtime_error("the profiles cannot be joined by a loft");

  Traced traced{checked_solids(sections.Shape()), {}};
  History history(*traced.shape, *profiles[0].shape, 0);
  history.add(sections.FirstShape(), Relation::Start, 0);
  history.add(sections.LastShape(), Relation::End, 0);
  const int count = static_cast<int>(profiles.size());
  for (int i = 0; i < count; ++i)
  {
    history.next_input(*profiles[i].shape, static_cast<std::uint32_t>(i));
    StripsBeside strips{sections, i, count - 1};
    if (ruled)
      history.follow_edges(strips);
    else
      history.follow_edges(sections);
  }
  traced.origins = history.take();
  return traced;
}

} // namespace allsmith
