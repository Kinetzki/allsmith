#include "bytes.hxx"
#include "support.hxx"

#include <BRep_Tool.hxx>
#include <BinTools.hxx>
#include <Poly_Triangulation.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Iterator.hxx>

#include <istream>
#include <sstream>
#include <stdexcept>
#include <utility>

namespace allsmith {

namespace {

// OCCT reads the corners of triangles as they are, and a wrong one would lead anywhere in memory.
void check_triangles(const TopoDS_Face& face)
{
  TopLoc_Location location;
  const occ::handle<Poly_Triangulation>& triangles = BRep_Tool::Triangulation(face, location);
  for (int i = 1; !triangles.IsNull() && i <= triangles->NbTriangles(); ++i)
  {
    int nodes[3];
    triangles->Triangle(i).Get(nodes[0], nodes[1], nodes[2]);
    for (const int node : nodes)
      if (node < 1 || node > triangles->NbNodes())
        throw std::out_of_range("a triangle has a corner that does not exist");
  }
}

} // namespace

std::unique_ptr<std::string> write_meshed(rust::Slice<const Operand> bodies)
{
  constexpr bool with_triangles = true, with_normals = false;
  std::ostringstream out;
  BinTools::Write(compound(bodies)->get(), out, with_triangles, with_normals, BinTools_FormatVersion_CURRENT);
  if (!out)
    throw std::runtime_error("the bodies could not be written");
  return std::make_unique<std::string>(out.str());
}

rust::Vec<Operand> read_meshed(rust::Slice<const std::uint8_t> bytes)
{
  ByteBuffer buffer(bytes);
  std::istream stream(&buffer);
  TopoDS_Shape all;
  BinTools::Read(all, stream);
  if (!stream || all.IsNull() || all.ShapeType() != TopAbs_COMPOUND)
    throw std::runtime_error("these are no stored bodies");

  rust::Vec<Operand> bodies;
  for (TopoDS_Iterator part(all); part.More(); part.Next())
  {
    std::shared_ptr<Shape> body = std::make_shared<Shape>(part.Value());
    if (count_solids(body->get()) == 0 || body->faces().IsEmpty())
      throw std::runtime_error("a stored body is no solid");
    for (int i = 1; i <= body->faces().Extent(); ++i)
      check_triangles(TopoDS::Face(body->faces().FindKey(i)));
    bodies.push_back(Operand{std::move(body)});
  }
  return bodies;
}

} // namespace allsmith
