#include "bytes.hxx"
#include "painting.hxx"
#include "reading.hxx"
#include "support.hxx"

#include <BRepBuilderAPI_GTransform.hxx>
#include <BRepBuilderAPI_Transform.hxx>
#include <Interface_InterfaceModel.hxx>
#include <STEPCAFControl_Reader.hxx>
#include <STEPConstruct_ExternRefs.hxx>
#include <StepAP214_AppliedExternalIdentificationAssignment.hxx>
#include <StepBasic_Document.hxx>
#include <StepBasic_ExternalSource.hxx>
#include <StepBasic_ProductDefinitionWithAssociatedDocuments.hxx>
#include <TCollection_HAsciiString.hxx>
#include <TopExp_Explorer.hxx>
#include <XSControl_WorkSession.hxx>
#include <gp_GTrsf.hxx>
#include <gp_Mat.hxx>

#include <istream>
#include <memory>
#include <stdexcept>

namespace allsmith {

namespace {

// A STEP file can name others that hold some of its parts. OCCT would open them, wherever on this computer or in
// the network they are. Returns how many there were.
std::uint32_t forget_other_files(const occ::handle<XSControl_WorkSession>& session)
{
  STEPConstruct_ExternRefs others(session);
  others.LoadExternRefs();
  const occ::handle<Interface_InterfaceModel> model = session->Model();
  const occ::handle<TCollection_HAsciiString> nothing = new TCollection_HAsciiString;
  for (int i = 1; i <= model->NbEntities(); ++i)
  {
    const occ::handle<Standard_Transient>& entity = model->Value(i);
    if (const auto file = occ::down_cast<StepBasic_Document>(entity); !file.IsNull())
    {
      file->SetId(nothing);
      file->SetName(nothing);
    }
    if (const auto name = occ::down_cast<StepAP214_AppliedExternalIdentificationAssignment>(entity); !name.IsNull())
    {
      name->SetAssignedId(nothing);
      name->SetSource({});
    }
    if (const auto product = occ::down_cast<StepBasic_ProductDefinitionWithAssociatedDocuments>(entity);
        !product.IsNull())
      product->SetDocIds({});
  }
  return static_cast<std::uint32_t>(others.NbExternRefs());
}

void read_only_shapes_and_colors(STEPCAFControl_Reader& reader)
{
  reader.SetColorMode(true);
  reader.SetNameMode(false);
  reader.SetLayerMode(false);
  reader.SetPropsMode(false);
  reader.SetMetaMode(false);
  reader.SetSHUOMode(false);
  reader.SetGDTMode(false);
  reader.SetMatMode(false);
  reader.SetViewMode(false);
}

// Stretches about the file's origin, as KiCad's STEP exporter does.
PaintedSolid scaled(const PaintedSolid& solid, const Point& scale)
{
  const auto& [x, y, z] = scale;
  std::unique_ptr<BRepBuilderAPI_ModifyShape> change;
  if (x == y && y == z)
  {
    // This keeps planes and cylinders. The general way turns every surface into a spline.
    gp_Trsf even;
    even.SetScaleFactor(x);
    change = std::make_unique<BRepBuilderAPI_Transform>(solid.shape, even);
  }
  else
  {
    gp_GTrsf uneven;
    uneven.SetVectorialPart(gp_Mat(x, 0, 0, 0, y, 0, 0, 0, z));
    change = std::make_unique<BRepBuilderAPI_GTransform>(solid.shape, uneven, true);
  }
  PaintedSolid result{change->Shape(), solid.color, {}};
  for (TopExp_Explorer face(solid.shape, TopAbs_FACE); face.More(); face.Next())
    result.faces[change->ModifiedShape(face.Current()).TShape().get()] = solid.color_of(face.Current());
  return result;
}

// Throws when the solid is broken beyond repair.
void add_solid(const PaintedSolid& solid, ColoredContent& content)
{
  const std::shared_ptr<Shape> shape = usable_solid(solid.shape);
  content.solids.push_back(Operand{shape});
  for (int i = 1; i <= shape->faces().Extent(); ++i)
    for (const std::uint8_t part : solid.color_of(shape->faces().FindKey(i)))
      content.colors.push_back(part);
}

} // namespace

ColoredContent read_colored_step(rust::Slice<const std::uint8_t> bytes, const Point& scale)
{
  ByteBuffer buffer(bytes);
  std::istream stream(&buffer);
  STEPCAFControl_Reader reader;
  read_only_shapes_and_colors(reader);
  if (reader.ReadStream("component.step", stream) != IFSelect_RetDone)
    throw std::runtime_error("this is not a readable STEP file");
  const std::uint32_t other_files = forget_other_files(reader.Reader().WS());
  const occ::handle<TDocStd_Document> document = new TDocStd_Document("BinXCAF");
  if (!reader.Transfer(document))
    throw std::runtime_error("the file contains no shape that can be used");

  const bool is_scaled = scale != Point{1, 1, 1};
  ColoredContent content{{}, {}, count_left_out(reader.Reader()) + other_files};
  for (const PaintedSolid& solid : painted_solids(document))
    try
    {
      add_solid(is_scaled ? scaled(solid, scale) : solid, content);
    }
    // One bad solid must not cost the user the others.
    catch (const std::exception&)
    {
      ++content.left_out;
    }
  if (content.solids.empty())
    throw std::runtime_error("the file contains no solid that can be used");
  return content;
}

} // namespace allsmith
