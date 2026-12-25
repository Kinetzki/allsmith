#include "painting.hxx"

#include <Quantity_Color.hxx>
#include <TDF_Label.hxx>
#include <TopLoc_Location.hxx>
#include <TopoDS_Iterator.hxx>
#include <XCAFDoc_ColorTool.hxx>
#include <XCAFDoc_DocumentTool.hxx>
#include <XCAFDoc_ShapeTool.hxx>

#include <algorithm>
#include <optional>
#include <stdexcept>

namespace allsmith {

namespace {

// KiCad shows what has no colour in this grey.
constexpr Color kNeutral{153, 153, 153};

// Assemblies of assemblies let a small file describe more solids than fit into memory.
constexpr std::size_t kMaxSolids = 10'000;

// Files can hold any number here, even NaN.
std::uint8_t to_byte(double value)
{
  return value > 0 ? static_cast<std::uint8_t>(std::min(value, 1.0) * 255 + 0.5) : std::uint8_t{0};
}

std::optional<Color> color_of(const TDF_Label& label)
{
  // KiCad looks for them in this order, and shows faces in the colour of curves if there is no other.
  for (const XCAFDoc_ColorType kind : {XCAFDoc_ColorSurf, XCAFDoc_ColorCurv, XCAFDoc_ColorGen})
  {
    Quantity_Color color;
    if (!XCAFDoc_ColorTool::GetColor(label, kind, color))
      continue;
    double red, green, blue;
    color.Values(red, green, blue, Quantity_TOC_sRGB);
    return Color{to_byte(red), to_byte(green), to_byte(blue)};
  }
  return std::nullopt;
}

Color look_up(const Paint& paint, const TopoDS_Shape& shape, const Color& otherwise)
{
  const auto own = paint.find(shape.TShape().get());
  return own == paint.end() ? otherwise : own->second;
}

// What lies deeper overrides the colour around it.
void paint_faces(const TopoDS_Shape& shape, const Color& around, const Paint& paint, Paint& faces)
{
  const Color color = look_up(paint, shape, around);
  if (shape.ShapeType() == TopAbs_FACE)
    faces[shape.TShape().get()] = color;
  else
    for (TopoDS_Iterator part(shape); part.More(); part.Next())
      paint_faces(part.Value(), color, paint, faces);
}

void collect_from_product(const TopoDS_Shape& shape, const Color& around, const Paint& paint,
                          std::vector<PaintedSolid>& solids)
{
  const Color color = look_up(paint, shape, around);
  if (shape.ShapeType() == TopAbs_SOLID)
  {
    if (solids.size() == kMaxSolids)
      throw std::length_error("the file holds more than 10,000 solids");
    PaintedSolid solid{shape, color, {}};
    paint_faces(shape, color, paint, solid.faces);
    solids.push_back(std::move(solid));
  }
  else if (shape.ShapeType() < TopAbs_SOLID)
    for (TopoDS_Iterator part(shape); part.More(); part.Next())
      collect_from_product(part.Value(), color, paint, solids);
}

// A label is a product, an assembly, or a place where one of them is used.
void collect_from_label(const TDF_Label& label, const TopLoc_Location& place, const Color& around,
                        std::vector<PaintedSolid>& solids)
{
  const Color color = color_of(label).value_or(around);
  TDF_Label used;
  NCollection_Sequence<TDF_Label> parts;
  if (XCAFDoc_ShapeTool::GetReferredShape(label, used))
    return collect_from_label(used, place * XCAFDoc_ShapeTool::GetLocation(label), color, solids);
  if (XCAFDoc_ShapeTool::IsAssembly(label))
  {
    XCAFDoc_ShapeTool::GetComponents(label, parts);
    for (const TDF_Label& part : parts)
      collect_from_label(part, place, color, solids);
    return;
  }

  Paint paint;
  XCAFDoc_ShapeTool::GetSubShapes(label, parts);
  for (const TDF_Label& part : parts)
    if (const std::optional<Color> own = color_of(part))
      paint[XCAFDoc_ShapeTool::GetShape(part).TShape().get()] = *own;
  const TopoDS_Shape product = XCAFDoc_ShapeTool::GetShape(label);
  if (!product.IsNull())
    collect_from_product(product.Moved(place), color, paint, solids);
}

} // namespace

Color PaintedSolid::color_of(const TopoDS_Shape& face) const { return look_up(faces, face, color); }

std::vector<PaintedSolid> painted_solids(const occ::handle<TDocStd_Document>& document)
{
  std::vector<PaintedSolid> solids;
  NCollection_Sequence<TDF_Label> roots;
  XCAFDoc_DocumentTool::ShapeTool(document->Main())->GetFreeShapes(roots);
  for (const TDF_Label& root : roots)
    collect_from_label(root, TopLoc_Location(), kNeutral, solids);
  return solids;
}

} // namespace allsmith
