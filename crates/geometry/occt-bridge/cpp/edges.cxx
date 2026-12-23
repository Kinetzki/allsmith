#include "neighborhood.hxx"

#include <BRepAdaptor_Curve.hxx>
#include <BRepAdaptor_Surface.hxx>
#include <BRep_Tool.hxx>
#include <GCPnts_AbscissaPoint.hxx>
#include <Geom2d_Curve.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Edge.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Vertex.hxx>

#include <algorithm>
#include <utility>

namespace allsmith {

namespace {

// Returns whether the edge is described against the direction of its curve.
bool describe_curve(const TopoDS_Edge& edge, EdgeData& data)
{
  const BRepAdaptor_Curve curve(edge);
  const double first = curve.FirstParameter(), last = curve.LastParameter();
  gp_Pnt start = curve.Value(first), end = curve.Value(last), origin;
  gp_Vec tangent;
  curve.D1((first + last) / 2, origin, tangent);
  gp_Dir direction = tangent.Magnitude() > gp::Resolution() ? gp_Dir(tangent) : gp_Dir(0, 0, 1);
  data.curve = CurveType::Other;
  data.radius = 0;
  if (curve.GetType() == GeomAbs_Line)
  {
    data.curve = CurveType::Line;
  }
  else if (curve.GetType() == GeomAbs_Circle)
  {
    data.curve = CurveType::Circle;
    data.radius = curve.Circle().Radius();
    origin = curve.Circle().Location();
    direction = curve.Circle().Axis().Direction();
  }
  // Swapping the ends too keeps lines running along their direction and arcs counter-clockwise.
  const bool is_backwards = data.curve != CurveType::Other && points_backwards(direction);
  if (is_backwards)
  {
    direction.Reverse();
    std::swap(start, end);
  }
  data.start = from_xyz(start.XYZ());
  data.end = from_xyz(end.XYZ());
  data.origin = from_xyz(origin.XYZ());
  data.direction = from_xyz(direction.XYZ());
  data.x_direction = from_xyz(stable_x(direction).XYZ());
  data.length = GCPnts_AbscissaPoint::Length(curve);
  return is_backwards;
}

gp_Vec normal_at_middle(const TopoDS_Edge& edge, const TopoDS_Face& face)
{
  double first, last;
  const occ::handle<Geom2d_Curve> trace = BRep_Tool::CurveOnSurface(edge, face, first, last);
  if (trace.IsNull())
    return {};
  const gp_Pnt2d at = trace->Value((first + last) / 2);
  gp_Pnt point;
  gp_Vec du, dv;
  // Without its bounds, which would be measured along every hole of the face each time.
  constexpr bool is_bounded = false;
  BRepAdaptor_Surface(face, is_bounded).D1(at.X(), at.Y(), point, du, dv);
  return du.Crossed(dv);
}

bool is_smooth(const TopoDS_Edge& edge, const ShapeList& sides)
{
  if (sides.Extent() != 2)
    return false;
  const gp_Vec a = normal_at_middle(edge, TopoDS::Face(sides.First()));
  const gp_Vec b = normal_at_middle(edge, TopoDS::Face(sides.Last()));
  const bool have_normals = a.Magnitude() > gp::Resolution() && b.Magnitude() > gp::Resolution();
  return have_normals && a.IsParallel(b, kSmoothAngle);
}

rust::Vec<std::uint32_t> without(const std::vector<std::uint32_t>& faces, const rust::Vec<std::uint32_t>& excluded)
{
  rust::Vec<std::uint32_t> kept;
  for (const std::uint32_t face : faces)
    if (std::find(excluded.begin(), excluded.end(), face) == excluded.end())
      kept.push_back(face);
  return kept;
}

} // namespace

rust::Vec<EdgeData> describe_edges(const Shape& shape)
{
  const Neighborhood neighborhood(shape);
  rust::Vec<EdgeData> all;
  for (int i = 1; i <= shape.edges().Extent(); ++i)
  {
    const TopoDS_Edge& edge = TopoDS::Edge(shape.edges().FindKey(i));
    EdgeData data{};
    const bool is_backwards = describe_curve(edge, data);
    const ShapeList& sides = neighborhood.sides(edge);
    for (const TopoDS_Shape& side : sides)
      data.sides.push_back(neighborhood.index(side));
    if (sides.Extent() == 2 && neighborhood.is_left_of(sides.First(), edge) == is_backwards)
      std::swap(data.sides[0], data.sides[1]);
    TopoDS_Vertex first, last;
    TopExp::Vertices(TopoDS::Edge(edge.Oriented(TopAbs_FORWARD)), first, last);
    data.at_start = without(neighborhood.at_corner(is_backwards ? last : first), data.sides);
    data.at_end = without(neighborhood.at_corner(is_backwards ? first : last), data.sides);
    data.smooth = is_smooth(edge, sides);
    all.push_back(std::move(data));
  }
  return all;
}

} // namespace allsmith
