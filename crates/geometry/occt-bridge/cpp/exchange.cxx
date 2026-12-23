#include "support.hxx"

#include <BRepCheck_Analyzer.hxx>
#include <Interface_InterfaceModel.hxx>
#include <STEPCAFControl_Writer.hxx>
#include <STEPControl_Reader.hxx>
#include <ShapeFix_Shape.hxx>
#include <StepShape_SolidModel.hxx>
#include <TCollection_ExtendedString.hxx>
#include <TDF_Label.hxx>
#include <TDataStd_Name.hxx>
#include <TDocStd_Document.hxx>
#include <TopExp_Explorer.hxx>
#include <TopLoc_Location.hxx>
#include <TransferBRep.hxx>
#include <Transfer_TransientProcess.hxx>
#include <XCAFDoc_DocumentTool.hxx>
#include <XCAFDoc_ShapeTool.hxx>
#include <XSControl_WorkSession.hxx>

#include <istream>
#include <sstream>
#include <stdexcept>
#include <streambuf>
#include <string>
#include <utility>

namespace allsmith {

namespace {

// Reads from memory that Rust owns, without a copy.
class ByteBuffer : public std::streambuf
{
public:
  explicit ByteBuffer(rust::Slice<const std::uint8_t> bytes)
  {
    char* begin = const_cast<char*>(reinterpret_cast<const char*>(bytes.data()));
    setg(begin, begin, begin + bytes.size());
  }
};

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

// Solids of the model that the reader made nothing of.
std::uint32_t count_unread(const STEPControl_Reader& reader)
{
  const occ::handle<Interface_InterfaceModel> model = reader.Model();
  const occ::handle<Transfer_TransientProcess> results = reader.WS()->MapReader();
  std::uint32_t count = 0;
  for (int i = 1; i <= model->NbEntities(); ++i)
  {
    const occ::handle<Standard_Transient>& entity = model->Value(i);
    if (entity->IsKind(STANDARD_TYPE(StepShape_SolidModel)) && TransferBRep::ShapeResult(results, entity).IsNull())
      ++count;
  }
  return count;
}

// Surfaces, curves and points that belong to no solid.
std::uint32_t count_loose(const TopoDS_Shape& shape)
{
  constexpr std::pair<TopAbs_ShapeEnum, TopAbs_ShapeEnum> kPartsOfWholes[] = {
      {TopAbs_SHELL, TopAbs_SOLID},
      {TopAbs_FACE, TopAbs_SHELL},
      {TopAbs_WIRE, TopAbs_FACE},
      {TopAbs_EDGE, TopAbs_WIRE},
      {TopAbs_VERTEX, TopAbs_EDGE},
  };
  std::uint32_t count = 0;
  for (const auto& [part, whole] : kPartsOfWholes)
    for (TopExp_Explorer loose(shape, part, whole); loose.More(); loose.Next())
      ++count;
  return count;
}

// Null when the solid is broken beyond repair, which must not cost the user the other solids.
std::shared_ptr<Shape> usable_solid(const TopoDS_Shape& raw)
{
  try
  {
    if (BRepCheck_Analyzer(raw).IsValid())
      return checked_solids(raw);
    ShapeFix_Shape healer(raw);
    healer.Perform();
    return checked_solids(healer.Shape());
  }
  catch (const std::exception&)
  {
    return nullptr;
  }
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

StepContent read_step(rust::Slice<const std::uint8_t> bytes)
{
  ByteBuffer buffer(bytes);
  std::istream stream(&buffer);
  STEPControl_Reader reader;
  if (reader.ReadStream("import.step", stream) != IFSelect_RetDone)
    throw std::runtime_error("this is not a readable STEP file");
  reader.TransferRoots();

  StepContent content{{}, count_unread(reader)};
  for (int i = 1; i <= reader.NbShapes(); ++i)
  {
    const TopoDS_Shape shape = reader.Shape(i);
    content.left_out += count_loose(shape);
    for (TopExp_Explorer solids(shape, TopAbs_SOLID); solids.More(); solids.Next())
      if (std::shared_ptr<Shape> solid = usable_solid(solids.Current()))
        content.solids.push_back(Operand{std::move(solid)});
      else
        ++content.left_out;
  }
  if (content.solids.empty())
    throw std::runtime_error("the file contains no solid that can be used");
  return content;
}

} // namespace allsmith
