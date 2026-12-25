// Bytes that Rust owns as a C++ stream.
#pragma once

#include "rust/cxx.h"

#include <cstdint>
#include <ios>
#include <streambuf>

namespace allsmith {

// Reads without a copy. It can seek, because OCCT's binary reader goes back to where a number started.
class ByteBuffer : public std::streambuf
{
public:
  explicit ByteBuffer(rust::Slice<const std::uint8_t> bytes)
  {
    char* begin = const_cast<char*>(reinterpret_cast<const char*>(bytes.data()));
    setg(begin, begin, begin + bytes.size());
  }

protected:
  pos_type seekoff(off_type offset, std::ios_base::seekdir from, std::ios_base::openmode) override
  {
    char* const start = from == std::ios_base::beg ? eback() : from == std::ios_base::cur ? gptr() : egptr();
    if (offset < eback() - start || offset > egptr() - start)
      return pos_type(off_type(-1));
    setg(eback(), start + offset, egptr());
    return pos_type(gptr() - eback());
  }

  pos_type seekpos(pos_type position, std::ios_base::openmode mode) override
  {
    return seekoff(off_type(position), std::ios_base::beg, mode);
  }
};

} // namespace allsmith
