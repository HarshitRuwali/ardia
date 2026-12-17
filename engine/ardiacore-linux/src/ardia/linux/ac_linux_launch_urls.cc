#include "ardia/linux/ac_linux_launch_urls.h"

#include <optional>
#include <utility>
#include <vector>

#include "ardia/core/ac_launch_switches.h"
#include "ardia/linux/ac_linux_launch_config.h"
#include "ardia/linux/ac_linux_open_urls.h"
#include "base/command_line.h"
#include "base/files/file_path.h"
#include "base/logging.h"
#include "base/no_destructor.h"
#include "url/gurl.h"

namespace ardia {

namespace {

linux_open_urls::Inbox& Pending() {
  static base::NoDestructor<linux_open_urls::Inbox> inbox;
  return *inbox;
}

LinuxOpenUrlsSink& Sink() {
  static base::NoDestructor<LinuxOpenUrlsSink> sink;
  return *sink;
}

std::vector<linux_open_urls::WindowAsk>& WindowRequests() {
  static base::NoDestructor<std::vector<linux_open_urls::WindowAsk>> requests;
  return *requests;
}

}

LinuxOpenUrlsSink::LinuxOpenUrlsSink() = default;
LinuxOpenUrlsSink::LinuxOpenUrlsSink(LinuxOpenUrlsSink&&) = default;
LinuxOpenUrlsSink& LinuxOpenUrlsSink::operator=(LinuxOpenUrlsSink&&) = default;
LinuxOpenUrlsSink::~LinuxOpenUrlsSink() = default;

void SetLinuxOpenUrlsSink(LinuxOpenUrlsSink sink) {
  Sink() = std::move(sink);
}

bool TakeLinuxLaunchUrls(const base::CommandLine& command_line, const std::vector<GURL>& urls, bool process_startup) {
  linux_open_urls::Launch launch;
  launch.background = ardiacore::BackgroundInstance();
  launch.process_startup = process_startup;
  launch.has_window = !process_startup && Sink().has_window && Sink().has_window.Run();
  const bool app_library = ardiacore::LinuxAppLibraryMode();
  if (app_library && process_startup) return false;
  for (const auto& [name, value] : command_line.GetSwitches()) {
    if (app_library && name == "no-startup-window") continue;
    launch.switches.push_back(name);
  }
  for (const GURL& url : urls) {
    if (!url.is_valid()) return false;
    launch.urls.push_back(url.spec());
  }
  std::optional<linux_open_urls::WindowAsk> window;
  if (app_library) window = linux_open_urls::ShellWindowFor(launch);
  if (window) {
    if (WindowRequests().size() < linux_open_urls::kPendingWindows) {
      WindowRequests().push_back(std::move(*window));
    } else {
      LOG(WARNING) << "Ardia dropped a window another launch asked for: too many are waiting";
    }
    if (Sink().arrived) Sink().arrived.Run();
    return true;
  }
  if (!linux_open_urls::ShellTakesLaunch(launch)) return false;
  if (Pending().Add(launch.urls) != launch.urls.size()) {
    LOG(WARNING) << "Ardia dropped links from another app: too many are waiting for a window";
  }
  if (Sink().arrived) Sink().arrived.Run();
  return true;
}

base::CommandLine LinuxLaunchWithoutUrls(const base::CommandLine& command_line) {
  base::CommandLine launch(command_line.GetProgram());
  for (const auto& [name, value] : command_line.GetSwitches()) launch.AppendSwitchNative(name, value);
  return launch;
}

bool LinuxOpenUrlsPending() {
  return !Pending().empty() || !WindowRequests().empty();
}

std::vector<std::string> TakeLinuxOpenUrls() {
  return Pending().Take();
}

std::vector<linux_open_urls::WindowAsk> TakeLinuxWindowRequests() {
  return std::exchange(WindowRequests(), {});
}

}
