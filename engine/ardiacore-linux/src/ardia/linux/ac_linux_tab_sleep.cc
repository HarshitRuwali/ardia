#include "ardia/linux/ac_linux_tab_sleep.h"

#include <cmath>
#include <optional>
#include <string_view>
#include <vector>

#include "ardia/desktop/ac_desktop_sleep_core.h"
#include "base/auto_reset.h"
#include "base/memory/weak_ptr.h"
#include "components/performance_manager/public/graph/page_node.h"
#include "content/public/browser/web_contents.h"

namespace performance_manager::policies {
extern bool (*g_ardia_keeps_page)(const PageNode* page_node);
extern bool (*g_ardia_memory_saver_keeps_page)(const PageNode* page_node);
}

namespace ardiacore {

namespace {

LinuxKeepCheck g_keep_check = nullptr;
bool g_chrome_reasons_only = false;

std::vector<int> LinuxKeptAwakeCodes(const LinuxTabKeptAwake& kept_awake) {
  std::vector<int> codes;
  if (kept_awake.posted_document) {
    codes.push_back(kLinuxKeptByPostedDocument);
  }
  if (kept_awake.before_unload) {
    codes.push_back(kLinuxKeptByBeforeUnload);
  }
  if (kept_awake.download) {
    codes.push_back(kLinuxKeptByDownload);
  }
  return codes;
}

bool KeepsPage(const performance_manager::PageNode* page) {
  if (g_chrome_reasons_only) {
    return false;
  }
  if (page->UsesWebRTC()) {
    return true;
  }
  base::WeakPtr<content::WebContents> contents = page->GetWebContents();
  return contents && !LinuxKeptAwakeCodes(g_keep_check(contents.get())).empty();
}

}

void AskBeforeLinuxDiscards(LinuxKeepCheck check) {
  g_keep_check = check;
  performance_manager::policies::g_ardia_keeps_page = &KeepsPage;
  performance_manager::policies::g_ardia_memory_saver_keeps_page = &KeepsPage;
}

std::optional<double> ParseLinuxSleepSeconds(const base::ListValue& args) {
  if (args.size() != 1 || !(args[0].is_int() || args[0].is_double())) {
    return std::nullopt;
  }
  const double seconds = args[0].GetDouble();
  if (!std::isfinite(seconds) || seconds < 0 ||
      seconds > kLinuxSleepLongestHiddenSeconds) {
    return std::nullopt;
  }
  return seconds;
}

base::ListValue SleepLinuxTabIfHidden(
    content::WebContents* contents,
    double seconds,
    const LinuxTabKeptAwake& kept_awake) {
  base::AutoReset<bool> chrome_reasons_only(&g_chrome_reasons_only, true);
  return ardia::desktop::SleepDesktopTabIfHidden(
      contents, seconds, LinuxKeptAwakeCodes(kept_awake));
}

base::ListValue SleepLinuxTabIfUnused(
    content::WebContents* contents,
    double seconds,
    const LinuxTabKeptAwake& kept_awake) {
  base::AutoReset<bool> chrome_reasons_only(&g_chrome_reasons_only, true);
  return ardia::desktop::SleepDesktopTabIfUnused(
      contents, seconds, LinuxKeptAwakeCodes(kept_awake));
}

std::optional<base::DictValue> AnswerLinuxSleepCall(
    std::string_view name,
    content::WebContents* contents,
    const base::DictValue& args) {
  const bool unused = name == "sleepIfUnused";
  if (!unused && name != "sleepIfHidden") {
    return std::nullopt;
  }
  const base::Value* given = args.Find("seconds");
  const double seconds =
      given && (given->is_int() || given->is_double()) ? given->GetDouble() : 0;
  const LinuxTabKeptAwake kept_awake =
      g_keep_check ? g_keep_check(contents) : LinuxTabKeptAwake();
  base::DictValue answer;
  answer.Set("keptBy",
             base::Value(
                 unused ? SleepLinuxTabIfUnused(contents, seconds, kept_awake)
                        : SleepLinuxTabIfHidden(contents, seconds, kept_awake)));
  return answer;
}

}
