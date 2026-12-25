#include "support.hxx"

#include <STEPCAFControl_Writer.hxx>
#include <TCollection_ExtendedString.hxx>
#include <TDF_Label.hxx>
#include <TDataStd_Name.hxx>
#include <TDocStd_Document.hxx>
#include <TopLoc_Location.hxx>
#include <XCAFDoc_DocumentTool.hxx>
#include <XCAFDoc_ShapeTool.hxx>

#include <sstream>
#include <stdexcept>
#include <string>

namespace allsmith {

namespace {

void set_name(const TDF_Label& label, const std::string& name)
{
  constexpr bool is_utf8 = true;
  TDataStd_Name::Set(label, TCollection_ExtendedString(name.c_str(), is_utf8));
}

bool is_placed(const Placed& item)
{
  constexpr std::array<double, 12> at_origin{1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
  return item.matrix != at_origin || !item.shape->get().Location().IsIdentity();
}

} // namespace

// One item becomes one product. Several become an assembly, where equal shapes share a product.
rust::Vec<std::uint8_t> write_step(rust::Slice<const Placed> items)
{
  if (items.empty())
    throw std::invalid_argument("there is nothing to export");
  const occ::handle<TDocStd_Document> document = new TDocStd_Document("BinXCAF");
  const occ::handle<XCAFDoc_ShapeTool> shapes = XCAFDoc_DocumentTool::ShapeTool(document->Main());

  // The document takes a shape's own location for a use of another product, so it goes into the
  // placement instead.
  const auto add_product = [&](const TopoDS_Shape& placed, const std::string& name) {
    const TopoDS_Shape shape = placed.Located(TopLoc_Location());
    TDF_Label label;
    if (!shapes->FindShape(shape, label))
    {
      label = shapes->AddShape(shape, false);
      set_name(label, name);
    }
    return label;
  };

  if (items.size() == 1 && !is_placed(items[0]))
  {
    add_product(items[0].shape->get(), std::string(items[0].name));
  }
  else
  {
    const TDF_Label assembly = shapes->NewShape();
    set_name(assembly, "Assembly");
    for (const Placed& item : items)
    {
      const std::string name(item.name);
      const TopoDS_Shape& shape = item.shape->get();
      const TDF_Label product = add_product(shape, name);
      const TopLoc_Location place = TopLoc_Location(to_transform(item.matrix)) * shape.Location();
      set_name(shapes->AddComponent(assembly, product, place), name);
    }
    shapes->UpdateAssemblies();
  }

  STEPCAFControl_Writer writer;
  writer.SetNameMode(true);
  if (!writer.Transfer(document, STEPControl_AsIs))
    throw std::runtime_error("the shapes could not be converted to STEP");
  std::ostringstream text;
  if (writer.WriteStream(text) != IFSelect_RetDone)
    throw std::runtime_error("the STEP file could not be written");

  const std::string written = text.str();
  rust::Vec<std::uint8_t> bytes;
  bytes.reserve(written.size());
  for (const char c : written)
    bytes.push_back(static_cast<std::uint8_t>(c));
  return bytes;
}

} // namespace allsmith
