#include "support.hxx"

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
#include <TopLoc_Location.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Compound.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Vertex.hxx>

#include <optional>
#include <set>
#include <stdexcept>
#include <utility>
#include <vector>

namespace allsmith {

namespace {

// The bodies of a part where they stand.
struct Side
{
  std::vector<TopoDS_Shape> bodies;
  TopoDS_Compound all;
  // The body of each face, in the order in which an explorer visits the faces of `all`.
  std::vector<std::size_t> owners;
  bool is_meshed = true;
};

Side side_of(rust::Slice<const Operand> bodies, const TopLoc_Location& place)
{
  const BRep_Builder builder;
  Side side;
  builder.MakeCompound(side.all);
  for (const Operand& body : bodies)
  {
    const TopoDS_Shape placed = body.shape->get().Moved(place);
    for (TopExp_Explorer face(placed, TopAbs_FACE); face.More(); face.Next())
    {
      TopLoc_Location location;
      if (BRep_Tool::Triangulation(TopoDS::Face(face.Current()), location).IsNull())
        side.is_meshed = false;
      side.owners.push_back(side.bodies.size());
    }
    side.bodies.push_back(placed);
    builder.Add(side.all, placed);
  }
  return side;
}

using Pairs = std::set<std::pair<std::size_t, std::size_t>>;

Pairs pairs_with_near_faces(const Side& first, const Side& second, double tolerance)
{
  // The tool keeps what it found in earlier shapes, so every comparison takes a new one.
  BRepExtrema_ShapeProximity look(first.all, second.all, tolerance);
  look.Perform();
  Pairs pairs;
  using Faces = TColStd_PackedMapOfInteger;
  for (NCollection_DataMap<int, Faces>::Iterator face(look.OverlapSubShapes1()); face.More(); face.Next())
    for (Faces::Iterator other(face.Value()); other.More(); other.Next())
      pairs.emplace(first.owners.at(face.Key()), second.owners.at(other.Key()));
  return pairs;
}

Pairs all_pairs(const Side& first, const Side& second)
{
  Pairs pairs;
  for (std::size_t a = 0; a < first.bodies.size(); ++a)
    for (std::size_t b = 0; b < second.bodies.size(); ++b)
      pairs.emplace(a, b);
  return pairs;
}

// Adds the pairs where one point of the body of `inner` lies in the body of `outer`. When their surfaces do not
// meet, the rest of it lies there too. `pair` puts the two numbers in order.
template <typename Pair>
void add_contained(const Side& inner, const Side& outer, Pair&& pair, Pairs& pairs)
{
  for (std::size_t o = 0; o < outer.bodies.size(); ++o)
    for (TopExp_Explorer solid(outer.bodies[o], TopAbs_SOLID); solid.More(); solid.Next())
    {
      Bnd_Box box;
      BRepBndLib::Add(solid.Current(), box);
      std::optional<BRepClass3d_SolidClassifier> classifier;
      for (std::size_t i = 0; i < inner.bodies.size(); ++i)
        for (TopExp_Explorer piece(inner.bodies[i], TopAbs_SOLID); piece.More(); piece.Next())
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

} // namespace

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
  Pairs found = a.is_meshed && b.is_meshed ? pairs_with_near_faces(a, b, tolerance) : all_pairs(a, b);
  add_contained(a, b, [](std::size_t inner, std::size_t outer) { return std::pair(inner, outer); }, found);
  add_contained(b, a, [](std::size_t inner, std::size_t outer) { return std::pair(outer, inner); }, found);

  rust::Vec<BodyPair> pairs;
  for (const auto& [one, other] : found)
    pairs.push_back(BodyPair{static_cast<std::uint32_t>(one), static_cast<std::uint32_t>(other)});
  return pairs;
}

} // namespace allsmith
