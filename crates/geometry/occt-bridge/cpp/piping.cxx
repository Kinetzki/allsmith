#include "history.hxx"

#include <BRepAlgoAPI_Cut.hxx>
#include <BRepBuilderAPI_MakeEdge.hxx>
#include <BRepBuilderAPI_MakeWire.hxx>
#include <BRepLib.hxx>
#include <BRepOffsetAPI_MakePipeShell.hxx>
#include <BRepTools.hxx>
#include <BRep_Builder.hxx>
#include <Geom2d_Line.hxx>
#include <Geom_CylindricalSurface.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Compound.hxx>
#include <TopoDS_Edge.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Vertex.hxx>
#include <TopoDS_Wire.hxx>
#include <gp_Ax3.hxx>

#include <cmath>
#include <optional>
#include <stdexcept>
#include <vector>

namespace allsmith {

namespace {

constexpr double kMostTurns = 200;

// A face made on the way to the result, with the part of the profile it came from and, for a
// side, the path edge it follows.
struct Made
{
  TopoDS_Shape face;
  Relation relation;
  int source;
  Indices along;
};

struct Pipe
{
  TopoDS_Shape solid;
  std::vector<Made> faces;
};

struct Path
{
  TopoDS_Wire wire;
  // Around which it winds. The profile keeps its angle to this instead of turning with the path.
  std::optional<gp_Dir> axis;
};

Pipe make_pipe(const TopoDS_Wire& outline, const Shape& profile, int profile_face, const Path& path)
{
  TopoDS_Vertex start, end;
  TopExp::Vertices(path.wire, start, end);
  BRepOffsetAPI_MakePipeShell pipe(path.wire);
  if (path.axis)
    pipe.SetMode(*path.axis);
  else
    pipe.SetTransitionMode(BRepBuilderAPI_RightCorner);
  pipe.Add(outline, start);
  if (!pipe.IsReady())
    throw std::runtime_error("the path cannot carry the profile");
  pipe.Build();
  if (!pipe.IsDone())
    throw std::runtime_error("the profile cannot follow the path");
  if (!pipe.MakeSolid())
    throw std::runtime_error("the swept shape is not closed");

  Pipe made{pipe.Shape(), {}};
  if (volume_of(made.solid) < 0)
    made.solid.Reverse();
  for (TopExp_Explorer edges(outline, TopAbs_EDGE); edges.More(); edges.Next())
  {
    const int source = profile.edges().FindIndex(edges.Current()) - 1;
    std::uint32_t segment = 0;
    for (const TopoDS_Shape& part : pipe.Generated(edges.Current()))
      for (TopExp_Explorer faces(part, TopAbs_FACE); faces.More(); faces.Next())
        made.faces.push_back({faces.Current(), Relation::FromEdge, source, {segment++}});
  }
  for (TopExp_Explorer faces(pipe.FirstShape(), TopAbs_FACE); faces.More(); faces.Next())
    made.faces.push_back({faces.Current(), Relation::Start, profile_face, {}});
  for (TopExp_Explorer faces(pipe.LastShape(), TopAbs_FACE); faces.More(); faces.Next())
    made.faces.push_back({faces.Current(), Relation::End, profile_face, {}});
  return made;
}

void cut_out(Pipe& body, const Pipe& hole)
{
  BRepAlgoAPI_Cut cut(body.solid, hole.solid);
  if (cut.HasErrors())
    throw std::runtime_error("the holes of the profile cannot be swept");
  std::vector<Made> kept;
  for (const std::vector<Made>& faces : {body.faces, hole.faces})
    for (const Made& made : faces)
    {
      const ShapeList modified = cut.Modified(made.face);
      for (const TopoDS_Shape& face : modified)
        kept.push_back({face, made.relation, made.source, made.along});
      if (modified.IsEmpty())
        kept.push_back(made);
    }
  body = {cut.Shape(), std::move(kept)};
}

// A straight line on the unrolled cylinder. Each turn gets a curve of its own: with a face that runs around its axis
// several times, cuts give an empty or an unchanged body and report no error.
TopoDS_Wire make_spiral(const Spiral& spiral)
{
  const double turn = spiral.left_handed ? -2 * M_PI : 2 * M_PI;
  const double length = std::hypot(turn, spiral.pitch) * spiral.turns;
  const occ::handle<Geom_CylindricalSurface> cylinder =
    new Geom_CylindricalSurface(gp_Ax3(to_axes(spiral.axis)), spiral.radius);
  const occ::handle<Geom2d_Line> line = new Geom2d_Line(gp_Pnt2d(0, 0), gp_Dir2d(turn, spiral.pitch));
  const int pieces = static_cast<int>(std::ceil(spiral.turns));
  BRepBuilderAPI_MakeWire wire;
  for (int i = 0; i < pieces; ++i)
  {
    BRepBuilderAPI_MakeEdge edge(line, cylinder, length * i / pieces, length * (i + 1) / pieces);
    if (!edge.IsDone() || !BRepLib::BuildCurves3d(edge.Edge()))
      throw std::runtime_error("the spiral cannot be drawn");
    wire.Add(edge.Edge());
  }
  if (!wire.IsDone())
    throw std::runtime_error("the turns of the spiral do not meet");
  return wire.Wire();
}

// A pipe carries one loop at a time, so holes are swept on their own and cut out.
Traced sweep_along(const Shape& profile, const Path& path)
{
  const BRep_Builder builder;
  TopoDS_Compound all;
  builder.MakeCompound(all);
  std::vector<Made> made;
  for (int i = 1; i <= profile.faces().Extent(); ++i)
  {
    const TopoDS_Face& face = TopoDS::Face(profile.faces().FindKey(i));
    const TopoDS_Wire outline = BRepTools::OuterWire(face);
    Pipe body = make_pipe(outline, profile, i - 1, path);
    for (TopExp_Explorer wires(face, TopAbs_WIRE); wires.More(); wires.Next())
      if (!wires.Current().IsSame(outline))
        cut_out(body, make_pipe(TopoDS::Wire(wires.Current()), profile, i - 1, path));
    builder.Add(all, body.solid);
    made.insert(made.end(), body.faces.begin(), body.faces.end());
  }

  Traced traced{checked_solids(all), {}};
  History history(*traced.shape, profile, 0);
  for (const Made& face : made)
    history.add(face.face, face.relation, face.source, face.along);
  traced.origins = history.take();
  return traced;
}

} // namespace

Traced sweep(const Shape& profile, const Shape& path)
{
  return sweep_along(profile, {TopoDS::Wire(path.get()), {}});
}

Traced coil(const Shape& profile, const Spiral& spiral)
{
  if (!(spiral.turns > 0 && spiral.turns <= kMostTurns))
    throw std::invalid_argument("a spiral needs more than 0 and at most 200 turns");
  if (!(spiral.radius > 0 && spiral.pitch > 0))
    throw std::invalid_argument("a spiral needs a radius and a pitch above 0");
  return sweep_along(profile, {make_spiral(spiral), to_direction(spiral.axis.normal)});
}

} // namespace allsmith
