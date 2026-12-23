#include "bridge.hxx"

#include <Message.hxx>
#include <Message_Messenger.hxx>
#include <Message_Printer.hxx>
#include <Message_PrinterOStream.hxx>

#include <cstdio>
#include <iostream>
#include <stdexcept>

#include <io.h>
#include <windows.h>

namespace allsmith {

// The worker's stdout belongs to the protocol, but OCCT prints to `std::cout` in many places.
// From here on everything written to file descriptor 1 goes to stderr instead.
void prepare_process()
{
  std::cout.flush();
  if (_dup2(_fileno(stderr), _fileno(stdout)) != 0)
    throw std::runtime_error("stdout could not be redirected to stderr");

  const occ::handle<Message_Messenger>& messenger = Message::DefaultMessenger();
  messenger->RemovePrinters(STANDARD_TYPE(Message_Printer));
  messenger->AddPrinter(new Message_PrinterOStream("cerr", false, Message_Fail));

  // A crash should end the process at once instead of opening a dialog.
  SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX);
}

} // namespace allsmith
