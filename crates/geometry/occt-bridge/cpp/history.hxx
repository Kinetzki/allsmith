// Collects which face of a result came from which part of an input.
#pragma once

#include "support.hxx"

namespace allsmith {

using Indices = rust::Vec<std::uint32_t>;

// The follow functions work with every OCCT builder. Those share method names, not a base class.
class History
{
public:
  History(const Shape& result, const Shape& input, std::uint32_t operand);

  // Continues with the next input of the same operation.
  void next_input(const Shape& input, std::uint32_t operand);

  template <typename Algorithm>
  void follow_faces(Algorithm& algorithm)
  {
    for (int i = 1; i <= input_->faces().Extent(); ++i)
    {
      const TopoDS_Shape& face = input_->faces().FindKey(i);
      const ShapeList kept = algorithm.Modified(face);
      add_all(kept, Relation::Kept, i - 1, {});
      if (kept.IsEmpty())
        add(face, Relation::Kept, i - 1);
      add_all(algorithm.Generated(face), Relation::FromFace, i - 1, {});
    }
  }

  template <typename Algorithm>
  void follow_edges(Algorithm& algorithm)
  {
    for (int i = 1; i <= input_->edges().Extent(); ++i)
    {
      const TopoDS_Shape& edge = input_->edges().FindKey(i);
      add_all(algorithm.Generated(edge), Relation::FromEdge, i - 1, faces_at(edge_faces_, edge));
    }
  }

  template <typename Algorithm>
  void follow_vertices(Algorithm& algorithm)
  {
    for (int i = 1; i <= vertex_faces_.Extent(); ++i)
    {
      const TopoDS_Shape& vertex = vertex_faces_.FindKey(i);
      add_all(algorithm.Generated(vertex), Relation::FromVertex, i - 1, faces_at(vertex_faces_, vertex));
    }
  }

  // Records `face` if it is part of the result.
  void add(const TopoDS_Shape& face, Relation relation, int source, Indices around = {});

  rust::Vec<Origin> take() { return std::move(origins_); }

private:
  void add_all(const ShapeList& faces, Relation relation, int source, const Indices& around);
  Indices faces_at(const EdgeFaces& map, const TopoDS_Shape& part) const;

  const Shape& result_;
  const Shape* input_ = nullptr;
  std::uint32_t operand_ = 0;
  EdgeFaces edge_faces_;
  EdgeFaces vertex_faces_;
  rust::Vec<Origin> origins_;
};

} // namespace allsmith
