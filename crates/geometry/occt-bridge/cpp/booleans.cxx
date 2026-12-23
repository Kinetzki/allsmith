#include "history.hxx"

#include <BOPAlgo_Operation.hxx>
#include <BRepAlgoAPI_BooleanOperation.hxx>
#include <ShapeUpgrade_UnifySameDomain.hxx>

#include <stdexcept>

namespace allsmith {

namespace {

BOPAlgo_Operation to_operation(BooleanKind kind)
{
  switch (kind)
  {
    case BooleanKind::Union:
      return BOPAlgo_FUSE;
    case BooleanKind::Cut:
      return BOPAlgo_CUT;
    case BooleanKind::Intersect:
      return BOPAlgo_COMMON;
  }
  throw std::invalid_argument("unknown boolean operation");
}

} // namespace

// The result is empty when nothing is left, for example where two bodies only touch.
Traced boolean(const Shape& target, rust::Slice<const Operand> tools, BooleanKind kind)
{
  ShapeList arguments, others;
  arguments.Append(target.get());
  bool is_complete = !target.faces().IsEmpty() && !tools.empty();
  for (const Operand& tool : tools)
  {
    others.Append(tool.shape->get());
    is_complete = is_complete && !tool.shape->faces().IsEmpty();
  }
  if (!is_complete)
    throw std::invalid_argument("a body to combine is empty");

  BRepAlgoAPI_BooleanOperation operation;
  operation.SetOperation(to_operation(kind));
  operation.SetArguments(arguments);
  operation.SetTools(others);
  // The inputs stay in the worker's cache, so their tolerances must not be widened in place.
  operation.SetNonDestructive(true);
  operation.Build();
  if (operation.HasErrors() || !operation.IsDone())
    throw std::runtime_error("the bodies cannot be combined");

  Traced traced{solids_of(operation.Shape()), {}};
  if (traced.shape->faces().IsEmpty())
    return traced;
  traced.shape = checked_solids(operation.Shape());
  History history(*traced.shape, target, 0);
  history.follow_faces(operation);
  for (std::size_t i = 0; i < tools.size(); ++i)
  {
    history.next_input(*tools[i].shape, static_cast<std::uint32_t>(i + 1));
    history.follow_faces(operation);
  }
  traced.origins = history.take();
  return traced;
}

// Merges neighbouring faces that lie on one surface, except across `kept_edges`.
Traced unify(const Shape& shape, rust::Slice<const std::uint32_t> kept_edges)
{
  const occ::handle<ShapeUpgrade_UnifySameDomain> unifier = new ShapeUpgrade_UnifySameDomain(shape.get());
  for (const std::uint32_t edge : kept_edges)
    unifier->KeepShape(shape_at(shape.edges(), edge));
  unifier->Build();

  Traced traced{checked_solids(unifier->Shape()), {}};
  History history(*traced.shape, shape, 0);
  history.follow_faces(*unifier->History());
  traced.origins = history.take();
  return traced;
}

} // namespace allsmith
