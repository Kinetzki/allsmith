#include "nearness.hxx"

#include <BRepAdaptor_Curve.hxx>
#include <BRepAdaptor_Surface.hxx>
#include <BRepAlgoAPI_Section.hxx>
#include <BRepBndLib.hxx>
#include <BRepExtrema_DistanceSS.hxx>
#include <BRepTools.hxx>
#include <BRepTopAdaptor_FClass2d.hxx>
#include <BRep_Tool.hxx>
#include <BVH_BoxSet.hxx>
#include <BVH_LinearBuilder.hxx>
#include <BVH_Tools.hxx>
#include <BVH_Traverse.hxx>
#include <Bnd_Box.hxx>
#include <BndLib_Add3dCurve.hxx>
#include <Extrema_ExtPS.hxx>
#include <NCollection_IndexedMap.hxx>
#include <Poly_Polygon3D.hxx>
#include <Poly_PolygonOnTriangulation.hxx>
#include <Poly_Triangulation.hxx>
#include <Precision.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>
#include <TopTools_ShapeMapHasher.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Edge.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Vertex.hxx>

#include <algorithm>
#include <cmath>
#include <limits>
#include <map>
#include <optional>
#include <stdexcept>
#include <tuple>

namespace allsmith {

namespace {

constexpr double kInfinity = std::numeric_limits<double>::infinity();

bool has_solids(const Side& side) { return TopExp_Explorer(side.all, TopAbs_SOLID).More(); }

// Where two faces or edges go through each other, if they do.
std::optional<gp_Pnt> crossing_of(const TopoDS_Shape& first, const TopoDS_Shape& second)
{
  Bnd_Box box, other;
  BRepBndLib::Add(first, box);
  BRepBndLib::Add(second, other);
  if (box.IsOut(other))
    return {};
  BRepAlgoAPI_Section section(first, second, false);
  section.Build();
  if (!section.IsDone())
    throw std::runtime_error("two shapes could not be compared");
  const TopExp_Explorer corner(section.Shape(), TopAbs_VERTEX);
  return corner.More() ? std::optional(BRep_Tool::Pnt(TopoDS::Vertex(corner.Current()))) : std::nullopt;
}

// A point that both sides have in common. One of them must be a single face or edge.
std::optional<gp_Pnt> shared_point(const Side& first, const Side& second, double strays)
{
  const auto [inner, outer] = has_solids(first) ? std::tie(second, first) : std::tie(first, second);
  Pairs contained;
  add_contained(inner, outer, true, contained);
  if (!contained.empty())
    return BRep_Tool::Pnt(TopoDS::Vertex(TopExp_Explorer(inner.all, TopAbs_VERTEX).Current()));
  const bool have_triangles = first.has_triangles && second.has_triangles;
  for (const auto& [one, other] : have_triangles ? near_pieces(first, second, strays)
                                                 : all_pairs(first.pieces.size(), second.pieces.size()))
    if (const std::optional<gp_Pnt> crossing = crossing_of(first.pieces.at(one), second.pieces.at(other)))
      return crossing;
  return {};
}

using Box = BVH_Box<double, 3>;
using Boxes = BVH_BoxSet<double, 3>;

const Box kAnywhere(BVH_Vec3d(-kInfinity, -kInfinity, -kInfinity), BVH_Vec3d(kInfinity, kInfinity, kInfinity));

BVH_Vec3d to_vector(const gp_Pnt& point) { return BVH_Vec3d(point.X(), point.Y(), point.Z()); }

Box to_box(const Bnd_Box& box) { return {to_vector(box.CornerMin()), to_vector(box.CornerMax())}; }

// The exact box around a straight or round edge.
Box box_around(const TopoDS_Edge& edge)
{
  if (BRep_Tool::Degenerated(edge))
    return {};
  if (!BRep_Tool::IsGeometric(edge))
    return kAnywhere;
  const BRepAdaptor_Curve curve(edge);
  if (curve.GetType() != GeomAbs_Line && curve.GetType() != GeomAbs_Circle)
    return kAnywhere;
  Bnd_Box box;
  BndLib_Add3dCurve::Add(curve, 0, box);
  return to_box(box);
}

// The exact box around a flat, cylindrical or conical face, which is the one around its edges.
Box box_around(const TopoDS_Face& face)
{
  const GeomAbs_SurfaceType kind = BRepAdaptor_Surface(face, false).GetType();
  if (kind != GeomAbs_Plane && kind != GeomAbs_Cylinder && kind != GeomAbs_Cone)
    return kAnywhere;
  Box box;
  for (TopExp_Explorer edge(face, TopAbs_EDGE); edge.More(); edge.Next())
    box.Combine(box_around(TopoDS::Edge(edge.Current())));
  return box;
}

// All corners, edges or faces of a side, each with boxes that hold it bit by bit.
class Pieces
{
public:
  // Triangles, and the lines along edges, lie beside what they stand for by up to `strays`.
  Pieces(const TopoDS_Shape& side, TopAbs_ShapeEnum kind, double strays) : strays_(strays, strays, strays)
  {
    TopExp::MapShapes(side, kind, shapes_);
    for (int number = 1; number <= shapes_.Extent(); ++number)
      if (kind == TopAbs_FACE)
        add_face(number, TopoDS::Face(shapes_(number)));
      else if (kind == TopAbs_EDGE)
        add_edge(number, TopoDS::Edge(shapes_(number)));
      else
        boxes_->Add(number, Box(to_vector(BRep_Tool::Pnt(TopoDS::Vertex(shapes_(number))))));
  }

  const TopoDS_Shape& shape(int number) const { return shapes_(number); }
  // Each comes with the number of its piece.
  Boxes& boxes() const { return *boxes_; }

private:
  void add(int number, const Box& bit, const Box& piece)
  {
    boxes_->Add(number, Box((bit.CornerMin() - strays_).cwiseMax(piece.CornerMin()),
                            (bit.CornerMax() + strays_).cwiseMin(piece.CornerMax())));
  }

  void add_whole(int number)
  {
    Bnd_Box box;
    BRepBndLib::Add(shapes_(number), box);
    boxes_->Add(number, to_box(box));
  }

  void add_face(int number, const TopoDS_Face& face)
  {
    TopLoc_Location place;
    const occ::handle<Poly_Triangulation> triangles = BRep_Tool::Triangulation(face, place);
    if (triangles.IsNull() || triangles->NbTriangles() == 0)
      return add_whole(number);
    const Box around = box_around(face);
    for (int i = 1; i <= triangles->NbTriangles(); ++i)
    {
      int nodes[3];
      triangles->Triangle(i).Get(nodes[0], nodes[1], nodes[2]);
      Box triangle;
      for (const int node : nodes)
        triangle.Add(to_vector(triangles->Node(node).Transformed(place)));
      add(number, triangle, around);
    }
  }

  void add_edge(int number, const TopoDS_Edge& edge)
  {
    if (BRep_Tool::Degenerated(edge))
      return;
    std::vector<BVH_Vec3d> nodes;
    TopLoc_Location place;
    occ::handle<Poly_Triangulation> triangles;
    occ::handle<Poly_PolygonOnTriangulation> line;
    BRep_Tool::PolygonOnTriangulation(edge, line, triangles, place);
    if (!line.IsNull())
      for (int i = 1; i <= line->NbNodes(); ++i)
        nodes.push_back(to_vector(triangles->Node(line->Node(i)).Transformed(place)));
    else if (const occ::handle<Poly_Polygon3D> own = BRep_Tool::Polygon3D(edge, place); !own.IsNull())
      for (const gp_Pnt& node : own->Nodes())
        nodes.push_back(to_vector(node.Transformed(place)));
    if (nodes.empty())
      return add_whole(number);
    const Box around = box_around(edge);
    for (std::size_t i = 1; i < nodes.size(); ++i)
    {
      Box stretch(nodes[i - 1]);
      stretch.Add(nodes[i]);
      add(number, stretch, around);
    }
  }

  const BVH_Vec3d strays_;
  NCollection_IndexedMap<TopoDS_Shape, TopTools_ShapeMapHasher> shapes_;
  // The usual builder takes eight times as long, which does not pay for a single question.
  const occ::handle<Boxes> boxes_ =
      new Boxes(new BVH_LinearBuilder<double, 3>(BVH_Constants_LeafNodeSizeDefault, BVH_Constants_MaxTreeDepth));
};

// Finds where corners are closest to a face. OCCT's own comparison goes through all edges of the face for every corner,
// and a perforated plate has thousands of both.
class Ground
{
public:
  explicit Ground(const TopoDS_Face& face) : surface_(face, false), area_(face, BRep_Tool::Tolerance(face))
  {
    double u, u_end, v, v_end;
    BRepTools::UVBounds(face, u, u_end, v, v_end);
    const auto at_least = [](double tolerance) { return std::max(tolerance, Precision::PConfusion()); };
    feet_.Initialize(surface_, u, u_end, v, v_end, at_least(surface_.UResolution(Precision::Confusion())),
                     at_least(surface_.VResolution(Precision::Confusion())));
  }

  Ground(const Ground&) = delete;
  Ground& operator=(const Ground&) = delete;

  // Nothing if the closest point lies on an edge of the face.
  std::optional<gp_Pnt> below(const gp_Pnt& corner)
  {
    feet_.Perform(corner);
    std::optional<gp_Pnt> closest;
    for (int i = 1; feet_.IsDone() && i <= feet_.NbExt(); ++i)
    {
      const Extrema_POnSurf& foot = feet_.Point(i);
      double u, v;
      foot.Parameter(u, v);
      const bool is_closer = !closest || corner.Distance(foot.Value()) < corner.Distance(*closest);
      if (is_closer && area_.Perform(gp_Pnt2d(u, v)) != TopAbs_OUT)
        closest = foot.Value();
    }
    return closest;
  }

private:
  // `feet_` keeps a pointer to it.
  const BRepAdaptor_Surface surface_;
  const BRepTopAdaptor_FClass2d area_;
  Extrema_ExtPS feet_;
};

// `direction` is that of a line or an axis, or the one that a plane faces.
struct Form
{
  enum Kind { Plane, Line, Cylinder, Cone, Circle, Other } kind;
  gp_Dir direction;
};

Form form_of(const TopoDS_Shape& piece)
{
  if (piece.ShapeType() == TopAbs_FACE)
  {
    const BRepAdaptor_Surface surface(TopoDS::Face(piece), false);
    switch (surface.GetType())
    {
      case GeomAbs_Plane: return {Form::Plane, surface.Plane().Axis().Direction()};
      case GeomAbs_Cylinder: return {Form::Cylinder, surface.Cylinder().Axis().Direction()};
      case GeomAbs_Cone: return {Form::Cone, surface.Cone().Axis().Direction()};
      default: return {Form::Other, {}};
    }
  }
  if (piece.ShapeType() == TopAbs_EDGE && BRep_Tool::IsGeometric(TopoDS::Edge(piece)))
  {
    const BRepAdaptor_Curve curve(TopoDS::Edge(piece));
    if (curve.GetType() == GeomAbs_Line)
      return {Form::Line, curve.Line().Direction()};
    if (curve.GetType() == GeomAbs_Circle)
      return {Form::Circle, curve.Circle().Axis().Direction()};
  }
  return {Form::Other, {}};
}

// Whether two pieces are nowhere closer to each other than where one of them ends, which other comparisons find. A
// straight line comes closer to a plane or goes away from it all along, and cylinders and cones are made of straight
// lines. What runs alongside is equally close everywhere.
bool is_closest_at_ends(const Form& one, const Form& other)
{
  const bool is_parallel = one.direction.IsParallel(other.direction, Precision::Angular());
  if (one.kind == Form::Plane || other.kind == Form::Plane)
  {
    const Form::Kind kind = one.kind == Form::Plane ? other.kind : one.kind;
    return kind == Form::Circle ? is_parallel : kind != Form::Other;
  }
  const auto is_straight = [](const Form& form) { return form.kind == Form::Line || form.kind == Form::Cylinder; };
  return is_parallel && is_straight(one) && is_straight(other);
}

// Compares the pieces of two sides, the closest ones first, until the others cannot be closer than `closest`.
class Approach final : public BVH_PairTraverse<double, 3>
{
public:
  Approach(const Pieces& ones, const Pieces& others, Distance& closest)
      : ones_(ones), others_(others), closest_(closest)
  {
    Select(ones.boxes().BVH(), others.boxes().BVH());
  }

  bool RejectNode(const BVH_Vec3d& min, const BVH_Vec3d& max, const BVH_Vec3d& other_min, const BVH_Vec3d& other_max,
                  double& apart) const override
  {
    apart = std::sqrt(BVH_Tools<double, 3>::BoxBoxSquareDistance(min, max, other_min, other_max));
    return RejectMetric(apart);
  }

  bool RejectMetric(const double& apart) const override { return apart > closest_.length - Precision::Confusion(); }

  bool IsMetricBetter(const double& apart, const double& other) const override { return apart < other; }

  bool Accept(const int one, const int other) override
  {
    const Box box = ones_.boxes().Box(one), other_box = others_.boxes().Box(other);
    double apart;
    if (RejectNode(box.CornerMin(), box.CornerMax(), other_box.CornerMin(), other_box.CornerMax(), apart))
      return false;
    const int number = ones_.boxes().Element(one), other_number = others_.boxes().Element(other);
    if (!compared_.emplace(number, other_number).second)
      return false;
    const TopoDS_Shape &piece = ones_.shape(number), &other_piece = others_.shape(other_number);
    if (piece.ShapeType() == TopAbs_VERTEX && other_piece.ShapeType() == TopAbs_FACE)
    {
      const gp_Pnt corner = BRep_Tool::Pnt(TopoDS::Vertex(piece));
      if (const std::optional<gp_Pnt> foot = ground(other_number, other_piece).below(corner))
        take(corner, *foot);
    }
    else if (piece.ShapeType() == TopAbs_FACE && other_piece.ShapeType() == TopAbs_VERTEX)
    {
      const gp_Pnt corner = BRep_Tool::Pnt(TopoDS::Vertex(other_piece));
      if (const std::optional<gp_Pnt> foot = ground(number, piece).below(corner))
        take(*foot, corner);
    }
    else if (!is_closest_at_ends(form_of(piece), form_of(other_piece)))
    {
      const BRepExtrema_DistanceSS look(piece, other_piece, Bnd_Box(), Bnd_Box(), closest_.length);
      for (int i = 1; i <= look.Seq1Value().Length(); ++i)
        take(look.Seq1Value()(i).Point(), look.Seq2Value()(i).Point());
    }
    return true;
  }

private:
  Ground& ground(int number, const TopoDS_Shape& face)
  {
    return grounds_.try_emplace(number, TopoDS::Face(face)).first->second;
  }

  void take(const gp_Pnt& point, const gp_Pnt& other)
  {
    const double length = point.Distance(other);
    if (length < closest_.length)
      closest_ = {length, from_xyz(point.XYZ()), from_xyz(other.XYZ())};
  }

  const Pieces& ones_;
  const Pieces& others_;
  Distance& closest_;
  Pairs compared_;
  // By the numbers of the faces.
  std::map<int, Ground> grounds_;
};

} // namespace

Distance nearest(rust::Slice<const Operand> first, rust::Slice<const Operand> second,
                 const std::array<double, 12>& matrix, double limit, double strays)
{
  const Side a = side_of(first, TopLoc_Location());
  const Side b = side_of(second, TopLoc_Location(to_transform(matrix)));
  // Whole bodies share no space here. But a single face or edge can go through the other side or lie in one of its
  // bodies, and comparing pieces does not find that.
  if (!has_solids(a) || !has_solids(b))
    if (const std::optional<gp_Pnt> shared = shared_point(a, b, strays))
      return {0, from_xyz(shared->XYZ()), from_xyz(shared->XYZ())};

  std::vector<Pieces> ones, others;
  for (const TopAbs_ShapeEnum kind : {TopAbs_VERTEX, TopAbs_EDGE, TopAbs_FACE})
  {
    ones.emplace_back(a.all, kind, strays / 2);
    others.emplace_back(b.all, kind, strays / 2);
  }
  Distance closest{limit, {}, {}};
  // What takes little time comes first and leaves less for the rest.
  for (const auto [one, other] : {std::pair(0, 0), {0, 1}, {1, 0}, {0, 2}, {2, 0}, {1, 1}, {1, 2}, {2, 1}, {2, 2}})
    Approach(ones[one], others[other], closest);
  return closest.length < limit ? closest : Distance{kInfinity, {}, {}};
}

} // namespace allsmith
