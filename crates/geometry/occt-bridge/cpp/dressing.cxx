#include "history.hxx"

#include <BRepAdaptor_Surface.hxx>
#include <BRepExtrema_DistShapeShape.hxx>
#include <BRepFilletAPI_MakeChamfer.hxx>
#include <BRepFilletAPI_MakeFillet.hxx>
#include <BRepOffsetAPI_MakeThickSolid.hxx>
#include <BRep_Builder.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Compound.hxx>
#include <TopoDS_Edge.hxx>
#include <TopoDS_Face.hxx>

#include <algorithm>
#include <cmath>
#include <optional>
#include <stdexcept>

namespace allsmith {

namespace {

constexpr double kShellTolerance = 1e-4;

// How the new walls of a shell meet.
struct Joining
{
  GeomAbs_JoinType corners;
  bool intersects_all;
};

// OCCT manages each rounded body with some of these only. The first keeps every corner sharp.
constexpr Joining kJoinings[] = {{GeomAbs_Intersection, false}, {GeomAbs_Intersection, true}, {GeomAbs_Arc, true}};

template <typename Algorithm, typename Add>
Traced dress(Algorithm& algorithm, const Shape& body, rust::Slice<const std::uint32_t> edges, const Add& add)
{
  if (edges.empty())
    throw std::invalid_argument("no edge is selected");
  for (const std::uint32_t index : edges)
  {
    const TopoDS_Edge& edge = TopoDS::Edge(shape_at(body.edges(), index));
    // An edge may already be part of the smooth chain that an earlier one started.
    if (algorithm.Contour(edge) == 0)
      add(edge);
    if (algorithm.Contour(edge) == 0)
      throw std::runtime_error("a selected edge has no corner to work on");
  }
  algorithm.Build();
  if (!algorithm.IsDone())
    throw std::runtime_error("the size does not fit on the selected edges");

  Traced traced{checked_solids(algorithm.Shape()), {}};
  History history(*traced.shape, body, 0);
  history.follow_faces(algorithm);
  history.follow_edges(algorithm);
  history.follow_vertices(algorithm);
  traced.origins = history.take();
  return traced;
}

// OCCT accepts walls thicker than the body and leaves a cavity turned inside out. No new side
// of a wall may come closer to an old one than the thickness.
bool walls_are_thick_enough(const Shape& body, const Traced& shelled, rust::Slice<const std::uint32_t> openings, double thickness)
{
  const BRep_Builder builder;
  TopoDS_Compound before, made;
  builder.MakeCompound(before);
  builder.MakeCompound(made);
  for (int i = 0; i < body.faces().Extent(); ++i)
    if (std::find(openings.begin(), openings.end(), static_cast<std::uint32_t>(i)) == openings.end())
      builder.Add(before, body.faces().FindKey(i + 1));
  for (const Origin& origin : shelled.origins)
    if (origin.relation == Relation::FromFace)
      builder.Add(made, shape_at(shelled.shape->faces(), origin.face));
  const BRepExtrema_DistShapeShape distance(before, made);
  return distance.IsDone() && distance.Value() > thickness - 2 * kShellTolerance;
}

std::optional<Traced> try_shell(const Shape& body, rust::Slice<const std::uint32_t> openings, double thickness, bool outward,
                                const Joining& joining)
{
  ShapeList removed;
  for (const std::uint32_t opening : openings)
    removed.Append(body.faces().FindKey(static_cast<int>(opening) + 1));
  BRepOffsetAPI_MakeThickSolid algorithm;
  algorithm.MakeThickSolidByJoin(
      body.get(), removed, outward ? thickness : -thickness, kShellTolerance, BRepOffset_Skin, joining.intersects_all, false,
      joining.corners);
  if (!algorithm.IsDone())
    return std::nullopt;

  Traced traced{checked_solids(algorithm.Shape()), {}};
  History history(*traced.shape, body, 0);
  history.follow_faces(algorithm);
  history.follow_edges(algorithm);
  traced.origins = history.take();
  if (!walls_are_thick_enough(body, traced, openings, thickness))
    return std::nullopt;
  return traced;
}

// The new side of such a wall has no size, which no way of joining the walls copes with.
bool is_rounded_with_radius(const TopoDS_Face& face, double radius, bool outward)
{
  constexpr double kSameRadius = 0.01;
  const BRepAdaptor_Surface surface(face);
  const auto matches = [&](double own, bool is_right_handed) {
    const bool bulges_out = is_right_handed == (face.Orientation() == TopAbs_FORWARD);
    return std::abs(own - radius) < kSameRadius && bulges_out != outward;
  };
  switch (surface.GetType())
  {
    case GeomAbs_Cylinder: return matches(surface.Cylinder().Radius(), surface.Cylinder().Direct());
    case GeomAbs_Sphere: return matches(surface.Sphere().Radius(), surface.Sphere().Direct());
    case GeomAbs_Torus: return matches(surface.Torus().MinorRadius(), surface.Torus().Direct());
    default: return false;
  }
}

} // namespace

Traced fillet(const Shape& body, rust::Slice<const std::uint32_t> edges, double radius)
{
  BRepFilletAPI_MakeFillet algorithm(body.get());
  return dress(algorithm, body, edges, [&](const TopoDS_Edge& edge) { algorithm.Add(radius, edge); });
}

Traced chamfer(const Shape& body, rust::Slice<const std::uint32_t> edges, double distance)
{
  BRepFilletAPI_MakeChamfer algorithm(body.get());
  return dress(algorithm, body, edges, [&](const TopoDS_Edge& edge) { algorithm.Add(distance, edge); });
}

Traced uneven_chamfer(const Shape& body, rust::Slice<const std::uint32_t> edges, double distance, std::uint32_t on,
                      double second)
{
  BRepFilletAPI_MakeChamfer algorithm(body.get());
  const TopoDS_Face& face = TopoDS::Face(shape_at(body.faces(), on));
  return dress(algorithm, body, edges, [&](const TopoDS_Edge& edge) { algorithm.Add(second, distance, edge, face); });
}

Traced shell(const Shape& body, rust::Slice<const std::uint32_t> openings, double thickness, bool outward)
{
  if (openings.empty())
    throw std::invalid_argument("a shell needs at least one opening");
  for (const std::uint32_t opening : openings)
    shape_at(body.faces(), opening);
  if (count_solids(body.get()) > 1)
    throw std::runtime_error("the body consists of separate pieces, and a shell needs one connected body");
  for (const Joining& joining : kJoinings)
    try
    {
      if (std::optional<Traced> traced = try_shell(body, openings, thickness, outward, joining))
        return std::move(*traced);
    }
    catch (const std::exception&)
    {
      // The next way may still work, and OCCT's reasons mean nothing to a user.
    }
  for (const TopoDS_Shape& face : body.faces())
    if (is_rounded_with_radius(TopoDS::Face(face), thickness, outward))
      throw std::runtime_error("a rounding of the body has the same radius, so make either a little larger or smaller");
  throw std::runtime_error(outward ? "the walls do not fit around the body" : "the walls do not fit inside the body");
}

} // namespace allsmith
