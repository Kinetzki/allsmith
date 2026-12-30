#include "nearness.hxx"

#include <BRepBndLib.hxx>
#include <BRepClass3d_SolidClassifier.hxx>
#include <BRepExtrema_ShapeProximity.hxx>
#include <BRep_Builder.hxx>
#include <BRep_Tool.hxx>
#include <Bnd_Box.hxx>
#include <Poly_Triangulation.hxx>
#include <Precision.hxx>
#include <TColStd_PackedMapOfInteger.hxx>
#include <TopExp_Explorer.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Edge.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Vertex.hxx>

#include <optional>
#include <stdexcept>

namespace allsmith {

Side side_of(rust::Slice<const Operand> bodies, const TopLoc_Location& place)
{
  const BRep_Builder builder;
  Side side;
  builder.MakeCompound(side.all);
  const auto add_piece = [&](const TopoDS_Shape& piece, bool has_triangles) {
    side.has_triangles = side.has_triangles && has_triangles;
    side.pieces.push_back(piece);
    side.owners.push_back(side.bodies.size());
  };
  for (const Operand& body : bodies)
  {
    const TopoDS_Shape placed = body.shape->get().Moved(place);
    TopLoc_Location location;
    for (TopExp_Explorer face(placed, TopAbs_FACE); face.More(); face.Next())
      add_piece(face.Current(), !BRep_Tool::Triangulation(TopoDS::Face(face.Current()), location).IsNull());
    if (placed.ShapeType() == TopAbs_EDGE)
      add_piece(placed, false);
    side.bodies.push_back(placed);
    builder.Add(side.all, placed);
  }
  return side;
}

Pairs all_pairs(std::size_t ones, std::size_t others)
{
  Pairs pairs;
  for (std::size_t one = 0; one < ones; ++one)
    for (std::size_t other = 0; other < others; ++other)
      pairs.emplace(one, other);
  return pairs;
}

Pairs near_pieces(const Side& first, const Side& second, double tolerance)
{
  // The tool keeps what it found in earlier shapes, so every comparison takes a new one.
  BRepExtrema_ShapeProximity look(first.all, second.all, tolerance);
  look.Perform();
  Pairs pairs;
  using Numbers = TColStd_PackedMapOfInteger;
  for (NCollection_DataMap<int, Numbers>::Iterator piece(look.OverlapSubShapes1()); piece.More(); piece.Next())
    for (Numbers::Iterator other(piece.Value()); other.More(); other.Next())
      pairs.emplace(piece.Key(), other.Key());
  return pairs;
}

void add_contained(const Side& inner, const Side& outer, bool is_inner_first, Pairs& pairs)
{
  const auto pair = [&](std::size_t i, std::size_t o) { return is_inner_first ? std::pair(i, o) : std::pair(o, i); };
  // A single face or edge is all in one piece.
  const auto kind_of_pieces = [](const TopoDS_Shape& body) {
    return TopExp_Explorer(body, TopAbs_SOLID).More() ? TopAbs_SOLID : body.ShapeType();
  };
  for (std::size_t o = 0; o < outer.bodies.size(); ++o)
    for (TopExp_Explorer solid(outer.bodies[o], TopAbs_SOLID); solid.More(); solid.Next())
    {
      Bnd_Box box;
      BRepBndLib::Add(solid.Current(), box);
      std::optional<BRepClass3d_SolidClassifier> classifier;
      for (std::size_t i = 0; i < inner.bodies.size(); ++i)
        for (TopExp_Explorer piece(inner.bodies[i], kind_of_pieces(inner.bodies[i])); piece.More(); piece.Next())
        {
          const TopExp_Explorer corner(piece.Current(), TopAbs_VERTEX);
          if (pairs.count(pair(i, o)) || !corner.More())
            continue;
          const gp_Pnt at = BRep_Tool::Pnt(TopoDS::Vertex(corner.Current()));
          if (box.IsOut(at))
            continue;
          if (!classifier)
            classifier.emplace(solid.Current());
          classifier->Perform(at, Precision::Confusion());
          if (classifier->State() != TopAbs_OUT)
            pairs.insert(pair(i, o));
        }
    }
}

Bounds bounds(rust::Slice<const Operand> bodies)
{
  Bnd_Box box;
  for (const Operand& body : bodies)
    BRepBndLib::Add(body.shape->get(), box);
  if (box.IsVoid())
    throw std::invalid_argument("there is no body to measure");
  return {from_xyz(box.CornerMin().XYZ()), from_xyz(box.CornerMax().XYZ())};
}

rust::Vec<BodyPair> near_bodies(rust::Slice<const Operand> first, rust::Slice<const Operand> second,
                                const std::array<double, 12>& matrix, double tolerance)
{
  const Side a = side_of(first, TopLoc_Location());
  const Side b = side_of(second, TopLoc_Location(to_transform(matrix)));
  Pairs found;
  if (a.has_triangles && b.has_triangles)
    for (const auto& [one, other] : near_pieces(a, b, tolerance))
      found.emplace(a.owners.at(one), b.owners.at(other));
  else
    found = all_pairs(a.bodies.size(), b.bodies.size());
  add_contained(a, b, true, found);
  add_contained(b, a, false, found);

  rust::Vec<BodyPair> pairs;
  for (const auto& [one, other] : found)
    pairs.push_back(BodyPair{static_cast<std::uint32_t>(one), static_cast<std::uint32_t>(other)});
  return pairs;
}

} // namespace allsmith
