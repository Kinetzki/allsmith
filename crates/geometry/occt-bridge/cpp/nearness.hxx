// Two parts beside each other, and which of their bodies, faces and edges are close as far as their triangles tell.
#pragma once

#include "support.hxx"

#include <TopLoc_Location.hxx>
#include <TopoDS_Compound.hxx>

#include <set>
#include <utility>
#include <vector>

namespace allsmith {

// The bodies of a part where they stand, or a single face or edge.
struct Side
{
  std::vector<TopoDS_Shape> bodies;
  TopoDS_Compound all;
  // The faces in the order in which an explorer visits those of `all`, or the edge.
  std::vector<TopoDS_Shape> pieces;
  // The body of each piece.
  std::vector<std::size_t> owners;
  // All pieces have some. An edge has none, and OCCT's quick look sees nothing else.
  bool has_triangles = true;
};

Side side_of(rust::Slice<const Operand> bodies, const TopLoc_Location& place);

// Bodies or pieces of the first side with those of the second, by their numbers.
using Pairs = std::set<std::pair<std::size_t, std::size_t>>;

Pairs all_pairs(std::size_t ones, std::size_t others);

// The pieces whose triangles come closer to each other than `tolerance`. All of them must have triangles.
Pairs near_pieces(const Side& first, const Side& second, double tolerance);

// Adds the bodies where one point of that of `inner` lies in that of `outer`. When their surfaces do not meet, the
// rest of it lies there too. `is_inner_first` tells the order of the two numbers.
void add_contained(const Side& inner, const Side& outer, bool is_inner_first, Pairs& pairs);

} // namespace allsmith
