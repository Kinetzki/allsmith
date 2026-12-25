#include "reading.hxx"

#include "bytes.hxx"
#include "support.hxx"

#include <BRepCheck_Analyzer.hxx>
#include <Interface_InterfaceModel.hxx>
#include <ShapeFix_Shape.hxx>
#include <ShapeFix_ShapeTolerance.hxx>
#include <StepShape_SolidModel.hxx>
#include <TopExp_Explorer.hxx>
#include <TransferBRep.hxx>
#include <Transfer_TransientProcess.hxx>
#include <XSControl_WorkSession.hxx>

#include <istream>
#include <stdexcept>
#include <utility>

namespace allsmith {

namespace {

// Numbers in files are rounded, which leaves gaps up to this many millimetres wide where edges meet.
constexpr double kRoundingGap = 1e-5;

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

} // namespace

std::uint32_t count_left_out(const STEPControl_Reader& reader)
{
  std::uint32_t count = count_unread(reader);
  for (int i = 1; i <= reader.NbShapes(); ++i)
    count += count_loose(reader.Shape(i));
  return count;
}

std::shared_ptr<Shape> usable_solid(const TopoDS_Shape& raw)
{
  const auto is_valid = [&] { return BRepCheck_Analyzer(raw).IsValid(); };
  if (is_valid())
    return checked_solids(raw);
  // This corrects curves of `raw` itself. What it returns is the last resort, because faces that it replaced may no
  // longer share their edges with the others.
  ShapeFix_Shape healer(raw);
  healer.Perform();
  ShapeFix_ShapeTolerance().LimitTolerance(raw, kRoundingGap);
  return checked_solids(is_valid() ? raw : healer.Shape());
}

StepContent read_step(rust::Slice<const std::uint8_t> bytes)
{
  ByteBuffer buffer(bytes);
  std::istream stream(&buffer);
  STEPControl_Reader reader;
  if (reader.ReadStream("import.step", stream) != IFSelect_RetDone)
    throw std::runtime_error("this is not a readable STEP file");
  reader.TransferRoots();

  StepContent content{{}, count_left_out(reader)};
  for (int i = 1; i <= reader.NbShapes(); ++i)
    for (TopExp_Explorer solids(reader.Shape(i), TopAbs_SOLID); solids.More(); solids.Next())
      try
      {
        content.solids.push_back(Operand{usable_solid(solids.Current())});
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
