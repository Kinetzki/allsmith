#include "support.hxx"

#include <BRepBuilderAPI_Copy.hxx>
#include <BRepLib_ToolTriangulatedShape.hxx>
#include <BRepMesh_IncrementalMesh.hxx>
#include <BRepTools.hxx>
#include <BRep_Tool.hxx>
#include <IMeshTools_Parameters.hxx>
#include <Poly_PolygonOnTriangulation.hxx>
#include <Poly_Triangulation.hxx>
#include <TopExp.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Edge.hxx>
#include <TopoDS_Face.hxx>

#include <cmath>
#include <stdexcept>
#include <utility>

namespace allsmith {

namespace {

void append(rust::Vec<float>& values, const gp_XYZ& p)
{
  for (const double value : {p.X(), p.Y(), p.Z()})
    values.push_back(static_cast<float>(value));
}

bool same_place(const rust::Vec<float>& positions, std::uint32_t a, std::uint32_t b)
{
  const auto at = [&](std::uint32_t node, int axis) { return positions[node * std::size_t{3} + axis]; };
  return at(a, 0) == at(b, 0) && at(a, 1) == at(b, 1) && at(a, 2) == at(b, 2);
}

std::uint32_t count_of(const rust::Vec<float>& values) { return static_cast<std::uint32_t>(values.size() / 3); }

void append_face(const TopoDS_Face& face, MeshData& mesh)
{
  TopLoc_Location location;
  const occ::handle<Poly_Triangulation>& triangles = BRep_Tool::Triangulation(face, location);
  if (triangles.IsNull())
    throw std::runtime_error("a face could not be tessellated");
  BRepLib_ToolTriangulatedShape::ComputeNormals(face, triangles);

  const gp_Trsf place = location.Transformation();
  const bool reversed = face.Orientation() == TopAbs_REVERSED;
  const std::uint32_t base = count_of(mesh.positions);
  const std::uint32_t start = static_cast<std::uint32_t>(mesh.indices.size());
  for (int i = 1; i <= triangles->NbNodes(); ++i)
  {
    append(mesh.positions, triangles->Node(i).Transformed(place).XYZ());
    const gp_Dir normal = triangles->Normal(i).Transformed(place);
    append(mesh.normals, (reversed ? normal.Reversed() : normal).XYZ());
  }
  for (int i = 1; i <= triangles->NbTriangles(); ++i)
  {
    int nodes[3];
    triangles->Triangle(i).Get(nodes[0], nodes[1], nodes[2]);
    if (reversed)
      std::swap(nodes[1], nodes[2]);
    const auto corner = [&](int at) { return base + static_cast<std::uint32_t>(nodes[at % 3] - 1); };
    // Poles of spheres and tips of cones hold several nodes at one place. A triangle with two
    // of them has no area, and without it the mesh is still closed.
    bool has_area = true;
    for (int at = 0; at < 3; ++at)
      has_area = has_area && !same_place(mesh.positions, corner(at), corner(at + 1));
    for (int at = 0; has_area && at < 3; ++at)
      mesh.indices.push_back(corner(at));
  }
  // Hidden-line removal would use them without the turn of the face's location.
  triangles->RemoveNormals();
  mesh.faces.push_back(Range{start, static_cast<std::uint32_t>(mesh.indices.size()) - start});
}

void append_edge(const TopoDS_Edge& edge, const TopoDS_Face& face, MeshData& mesh)
{
  TopLoc_Location location;
  const occ::handle<Poly_Triangulation>& triangles = BRep_Tool::Triangulation(face, location);
  const occ::handle<Poly_PolygonOnTriangulation>& line = BRep_Tool::PolygonOnTriangulation(edge, triangles, location);
  if (line.IsNull())
    throw std::runtime_error("an edge could not be tessellated");
  const std::uint32_t start = count_of(mesh.edge_positions);
  for (int i = 1; i <= line->NbNodes(); ++i)
    append(mesh.edge_positions, triangles->Node(line->Node(i)).Transformed(location.Transformation()).XYZ());
  mesh.edges.push_back(Range{start, static_cast<std::uint32_t>(line->NbNodes())});
}

// New faces and edges on the same curves and surfaces, without triangles.
std::shared_ptr<Shape> copy_of(const Shape& shape)
{
  constexpr bool with_geometry = false, with_triangles = false;
  std::shared_ptr<Shape> copy =
      std::make_shared<Shape>(BRepBuilderAPI_Copy(shape.get(), with_geometry, with_triangles).Shape());
  // Names and colours go by the number of a face.
  if (copy->faces().Extent() != shape.faces().Extent())
    throw std::runtime_error("the shape could not be copied");
  return copy;
}

} // namespace

MeshData tessellate(const Shape& shape, double linear, double degrees)
{
  // Triangles from an earlier, finer request would be reused, and the result must not depend
  // on what was asked before.
  BRepTools::Clean(shape.get());
  const BRepMesh_IncrementalMesh mesher(shape.get(), linear, false, degrees * M_PI / 180.0, true);
  if (!mesher.IsDone())
    throw std::runtime_error("the shape could not be tessellated");

  MeshData mesh{};
  for (int i = 1; i <= shape.faces().Extent(); ++i)
    append_face(TopoDS::Face(shape.faces().FindKey(i)), mesh);
  EdgeFaces faces;
  TopExp::MapShapesAndUniqueAncestors(shape.get(), TopAbs_EDGE, TopAbs_FACE, faces);
  for (int i = 1; i <= shape.edges().Extent(); ++i)
  {
    const TopoDS_Edge& edge = TopoDS::Edge(shape.edges().FindKey(i));
    append_edge(edge, TopoDS::Face(faces.FindFromKey(edge).First()), mesh);
  }
  BRepTools::Clean(shape.get());
  return mesh;
}

// A copy that keeps its triangles. Faces that cannot be meshed have none.
std::shared_ptr<Shape> meshed(const Shape& shape, double linear, double degrees)
{
  std::shared_ptr<Shape> copy = copy_of(shape);
  IMeshTools_Parameters wanted;
  wanted.Deflection = linear;
  wanted.Angle = degrees * M_PI / 180.0;
  wanted.InParallel = true;
  // The usual one needs eleven times as long for a face with 500 holes.
  wanted.MeshAlgo = IMeshTools_MeshAlgoType_Delabella;
  const BRepMesh_IncrementalMesh mesher(copy->get(), wanted);
  if (!mesher.IsDone())
    throw std::runtime_error("the shape could not be tessellated");
  return copy;
}

std::shared_ptr<Shape> without_triangles(const Shape& shape) { return copy_of(shape); }

// The triangles that the bodies keep, without lines for edges.
MeshData stored_mesh(rust::Slice<const Operand> bodies)
{
  MeshData mesh{};
  for (const Operand& body : bodies)
    for (int i = 1; i <= body.shape->faces().Extent(); ++i)
    {
      const TopoDS_Face& face = TopoDS::Face(body.shape->faces().FindKey(i));
      TopLoc_Location location;
      if (BRep_Tool::Triangulation(face, location).IsNull())
        mesh.faces.push_back(Range{static_cast<std::uint32_t>(mesh.indices.size()), 0});
      else
        append_face(face, mesh);
    }
  return mesh;
}

} // namespace allsmith
