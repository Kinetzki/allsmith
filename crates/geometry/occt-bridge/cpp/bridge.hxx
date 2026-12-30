// Everything Rust may call. Each function that is not `noexcept` may throw: the catch below
// turns any exception into a Rust `Err`, so none ever unwinds into Rust.
#pragma once

#include "rust/cxx.h"

#include <NCollection_IndexedMap.hxx>
#include <Standard_Failure.hxx>
#include <TopTools_ShapeMapHasher.hxx>
#include <TopoDS_Shape.hxx>

#include <array>
#include <cstdint>
#include <exception>
#include <memory>
#include <string>

namespace rust {
namespace behavior {
template <typename Try, typename Fail>
static void trycatch(Try&& func, Fail&& fail) noexcept
{
  try
  {
    func();
  }
  catch (const Standard_Failure& failure)
  {
    const std::string text = failure.what();
    fail(text.empty() ? failure.ExceptionType() : text.c_str());
  }
  catch (const std::exception& failure)
  {
    fail(failure.what());
  }
  catch (...)
  {
    fail("unknown C++ exception");
  }
}
} // namespace behavior
} // namespace rust

namespace allsmith {

using ShapeMap = NCollection_IndexedMap<TopoDS_Shape, TopTools_ShapeMapHasher>;
using Point = std::array<double, 3>;

// An immutable shape with a fixed numbering of its faces and edges.
class Shape
{
public:
  explicit Shape(const TopoDS_Shape& shape);

  const TopoDS_Shape& get() const { return shape_; }
  const ShapeMap& faces() const { return faces_; }

  // Edges a user can see: no seams of round faces and no collapsed edges at poles.
  const ShapeMap& edges() const { return edges_; }

private:
  TopoDS_Shape shape_;
  ShapeMap faces_;
  ShapeMap edges_;
};

struct Frame;
struct Region;
struct Segment;
struct Spiral;
struct RoundFace;
struct Profile;
struct Traced;
struct Operand;
struct Placed;
struct StepContent;
struct ColoredContent;
struct FaceData;
struct EdgeData;
struct ItemColor;
struct Measures;
struct MeshData;
struct ViewData;
struct ViewStretches;
struct MoreLines;
struct Line2;
struct Bounds;
struct BodyPair;
struct Distance;
enum class BooleanKind : std::uint8_t;

void prepare_process();

Profile make_profile(const Frame& frame, rust::Slice<const Region> regions);
std::shared_ptr<Shape> make_path(const Frame& frame, rust::Slice<const Segment> segments);

Traced extrude(const Shape& profile, const Point& vector);
Traced revolve(const Shape& profile, const Point& origin, const Point& direction, double degrees);
Traced sweep(const Shape& profile, const Shape& path);
Traced coil(const Shape& profile, const Spiral& spiral);
Traced loft(rust::Slice<const Operand> profiles, bool ruled);

Traced boolean(const Shape& target, rust::Slice<const Operand> tools, BooleanKind kind);
Traced unify(const Shape& shape, rust::Slice<const std::uint32_t> kept_edges);

Traced fillet(const Shape& body, rust::Slice<const std::uint32_t> edges, double radius);
Traced chamfer(const Shape& body, rust::Slice<const std::uint32_t> edges, double distance);
Traced uneven_chamfer(const Shape& body, rust::Slice<const std::uint32_t> edges, double distance, std::uint32_t on,
                      double second);
Traced shell(const Shape& body, rust::Slice<const std::uint32_t> openings, double thickness, bool outward);

Traced transformed(const Shape& shape, const std::array<double, 12>& matrix);
std::shared_ptr<Shape> compound(rust::Slice<const Operand> parts);

std::uint32_t face_count(const Shape& shape) noexcept;
rust::Vec<FaceData> describe_faces(const Shape& shape);
rust::Vec<EdgeData> describe_edges(const Shape& shape);
Measures measure(const Shape& shape);
std::shared_ptr<Shape> face_of(const Shape& shape, std::uint32_t index);
std::shared_ptr<Shape> edge_of(const Shape& shape, std::uint32_t index);
RoundFace round_face(const Shape& shape, std::uint32_t index);
bool is_solid_around(const Shape& shape, const Frame& circle, double radius);

MeshData tessellate(const Shape& shape, double linear, double degrees);
std::shared_ptr<Shape> meshed(const Shape& shape, double linear, double degrees);
std::shared_ptr<Shape> without_triangles(const Shape& shape);
MeshData stored_mesh(rust::Slice<const Operand> bodies);

rust::Vec<std::uint8_t> write_step(rust::Slice<const Placed> items, rust::Slice<const ItemColor> colors);
StepContent read_step(rust::Slice<const std::uint8_t> bytes);
ColoredContent read_colored_step(rust::Slice<const std::uint8_t> bytes, const Point& scale);
std::unique_ptr<std::string> write_meshed(rust::Slice<const Operand> bodies);
rust::Vec<Operand> read_meshed(rust::Slice<const std::uint8_t> bytes);

Bounds bounds(rust::Slice<const Operand> bodies);
rust::Vec<BodyPair> near_bodies(rust::Slice<const Operand> first, rust::Slice<const Operand> second,
                                const std::array<double, 12>& matrix, double tolerance);
Distance nearest(rust::Slice<const Operand> first, rust::Slice<const Operand> second,
                 const std::array<double, 12>& matrix, double limit, double strays);

ViewData project(rust::Slice<const Placed> items, const Frame& view, MoreLines more, double tolerance);
ViewStretches project_meshed(rust::Slice<const Placed> items, const Frame& view, MoreLines more);
rust::Vec<Line2> outline(const Shape& shape, std::uint32_t face, const Frame& view, double tolerance);
rust::Vec<double> points_along(const Shape& shape, std::uint32_t edge, double tolerance);

} // namespace allsmith
