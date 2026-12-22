#include <cassert>
#include <cstdio>
#include <limits>
#include <string_view>
#include <vector>

#include "ardia/linux/ac_linux_tab_sleep.h"
#include "chrome/browser/performance_manager/policies/discard_eligibility_policy.h"
#include "chrome/browser/performance_manager/policies/page_discarding_helper.h"
#include "components/performance_manager/public/performance_manager.h"

namespace performance_manager::policies {
bool (*g_ardia_keeps_page)(const PageNode* page_node) = nullptr;
bool (*g_ardia_memory_saver_keeps_page)(const PageNode* page_node) = nullptr;
}

using namespace ardiacore;
namespace policies = performance_manager::policies;
using performance_manager::PerformanceManager;

namespace {

base::ListValue Args(base::Value value) {
  base::ListValue list;
  list.Append(std::move(value));
  return list;
}

std::vector<int> Codes(const base::ListValue& list) {
  std::vector<int> codes;
  for (size_t index = 0; index < list.size(); ++index) {
    assert(list[index].is_int());
    codes.push_back(list[index].GetInt());
  }
  return codes;
}

struct World {
  content::WebContents contents;
  performance_manager::Graph graph;
  performance_manager::PageNode page;
  policies::DiscardEligibilityPolicy eligibility;
  policies::PageDiscardingHelper discarding;
  World() {
    policies::g_ardia_keeps_page = nullptr;
    policies::g_ardia_memory_saver_keeps_page = nullptr;
    page.web_contents = &contents;
    graph.eligibility = &eligibility;
    graph.discarding = &discarding;
    page.graph = &graph;
    PerformanceManager::available = true;
    PerformanceManager::contents = &contents;
    PerformanceManager::page = &page;
  }
};

const std::vector<int> kUnavailable{kLinuxSleepUnavailable};

void ParsesHiddenTime() {
  assert(ParseLinuxSleepSeconds(Args(base::Value(3600))) == 3600.0);
  assert(ParseLinuxSleepSeconds(Args(base::Value(1.5))) == 1.5);
  assert(ParseLinuxSleepSeconds(Args(base::Value(0))) == 0.0);
  assert(!ParseLinuxSleepSeconds(base::ListValue()));
  assert(!ParseLinuxSleepSeconds(Args(base::Value(-1))));
  assert(!ParseLinuxSleepSeconds(Args(base::Value(std::numeric_limits<double>::infinity()))));
  assert(!ParseLinuxSleepSeconds(Args(base::Value(std::numeric_limits<double>::quiet_NaN()))));
  assert(!ParseLinuxSleepSeconds(Args(base::Value(1e9))));
  assert(!ParseLinuxSleepSeconds(Args(base::Value("3600"))));
  assert(!ParseLinuxSleepSeconds(Args(base::Value(true))));
  base::ListValue two;
  two.Append(base::Value(1));
  two.Append(base::Value(2));
  assert(!ParseLinuxSleepSeconds(two));
}

void SleepsAnEligibleTab() {
  World w;
  assert(Codes(SleepLinuxTabIfHidden(&w.contents, 3600)).empty());
  assert(w.eligibility.asked_page == &w.page);
  assert(w.eligibility.asked_reason == policies::DiscardEligibilityPolicy::DiscardReason::PROACTIVE);
  assert(w.eligibility.asked_seconds == 3600);
  assert(w.discarding.discarded.size() == 1 && w.discarding.discarded[0] == std::vector<const performance_manager::PageNode*>{&w.page});
  assert(w.discarding.reasons[0] == policies::DiscardEligibilityPolicy::DiscardReason::PROACTIVE);
}

void AnAsleepTabIsNeverAFreshSleep() {
  World w;
  assert(Codes(SleepLinuxTabIfHidden(&w.contents, 3600)).empty());
  w.contents.discarded = true;
  assert(Codes(SleepLinuxTabIfHidden(&w.contents, 3600)) == kUnavailable);
  assert(Codes(SleepLinuxTabIfUnused(&w.contents, 3600, {})) == kUnavailable);
  w.eligibility.result = policies::CanDiscardResult::kProtected;
  w.eligibility.reasons = {policies::CannotDiscardReason::kNotificationsEnabled};
  assert(Codes(SleepLinuxTabIfUnused(&w.contents, 3600, {})) == kUnavailable);
  assert(w.discarding.discarded.size() == 1);
  PerformanceManager::available = false;
  assert(Codes(SleepLinuxTabIfHidden(&w.contents, 3600)) == kUnavailable);
}

void ReportsWhatKeptIt() {
  World w;
  w.eligibility.result = policies::CanDiscardResult::kProtected;
  w.eligibility.reasons = {policies::CannotDiscardReason::kVisible, policies::CannotDiscardReason::kFormInteractions};
  assert(Codes(SleepLinuxTabIfHidden(&w.contents, 600)) == (std::vector<int>{3, 26}));
  assert(w.discarding.discarded.empty());
  w.eligibility.result = policies::CanDiscardResult::kDisallowed;
  w.eligibility.reasons = {};
  assert(Codes(SleepLinuxTabIfHidden(&w.contents, 600)) == kUnavailable);
  assert(w.discarding.discarded.empty());
}

void UnavailableWithoutChrome() {
  {
    World w;
    assert(Codes(SleepLinuxTabIfHidden(nullptr, 60)) == kUnavailable);
    PerformanceManager::available = false;
    assert(Codes(SleepLinuxTabIfHidden(&w.contents, 60)) == kUnavailable);
  }
  {
    World w;
    content::WebContents other;
    assert(Codes(SleepLinuxTabIfHidden(&other, 60)) == kUnavailable);
  }
  {
    World w;
    w.graph.eligibility = nullptr;
    assert(Codes(SleepLinuxTabIfHidden(&w.contents, 60)) == kUnavailable);
  }
  {
    World w;
    w.graph.discarding = nullptr;
    assert(Codes(SleepLinuxTabIfHidden(&w.contents, 60)) == kUnavailable && w.eligibility.asked_page == nullptr);
  }
  {
    World w;
    w.discarding.succeed = false;
    assert(Codes(SleepLinuxTabIfHidden(&w.contents, 60)) == kUnavailable && w.discarding.discarded.size() == 1);
  }
}

void HardKeepsRefuseEvenWhenChromeWouldSleep() {
  World w;
  assert(Codes(SleepLinuxTabIfHidden(&w.contents, 60, {.posted_document = true, .before_unload = true, .download = true})) == (std::vector<int>{100, 101, 102}));
  assert(Codes(SleepLinuxTabIfUnused(&w.contents, 60, {.download = true})) == (std::vector<int>{102}));
  assert(w.discarding.discarded.empty());
}

void ALiveWebRTCPeerKeepsTheTabUntilItCloses() {
  using R = policies::CannotDiscardReason;
  World w;
  w.page.uses_web_rtc = true;
  assert(Codes(SleepLinuxTabIfHidden(&w.contents, 60)) == (std::vector<int>{ardia::desktop::kDesktopKeptByLiveWebRTC}));
  assert(Codes(SleepLinuxTabIfUnused(&w.contents, 60, {})) == (std::vector<int>{104}));
  assert(Codes(SleepLinuxTabIfHidden(&w.contents, 60, {.download = true})) == (std::vector<int>{102, 104}));
  w.eligibility.result = policies::CanDiscardResult::kProtected;
  w.eligibility.reasons = {R::kNotificationsEnabled, R::kBackgroundActivity};
  assert(Codes(SleepLinuxTabIfUnused(&w.contents, 60, {})) == (std::vector<int>{104, 13, 25}));
  assert(w.discarding.discarded.empty());
  w.page.uses_web_rtc = false;
  w.eligibility.result = policies::CanDiscardResult::kEligible;
  w.eligibility.reasons = {};
  assert(Codes(SleepLinuxTabIfHidden(&w.contents, 60)).empty());
  assert(w.discarding.discarded.size() == 1);
}

using DiscardReason = policies::DiscardEligibilityPolicy::DiscardReason;

const DiscardReason kChromesOwnDiscards[] = {DiscardReason::URGENT, DiscardReason::PROACTIVE, DiscardReason::SUGGESTED,
                                             DiscardReason::FROZEN_WITH_GROWING_MEMORY};

LinuxTabKeptAwake g_kept;
content::WebContents* g_asked = nullptr;

LinuxTabKeptAwake CheckForTesting(content::WebContents* contents) {
  g_asked = contents;
  return g_kept;
}

struct AskedWorld : World {
  AskedWorld() {
    g_kept = {};
    g_asked = nullptr;
    AskBeforeLinuxDiscards(&CheckForTesting);
  }
  bool ChromeDiscards(DiscardReason reason) { return discarding.ImmediatelyDiscardMultiplePages({&page}, reason); }
  bool MemorySaverTimerRearms() { return policies::g_ardia_memory_saver_keeps_page(&page); }
};

void ChromesOwnDiscardsSpareEveryKeptPage() {
  const LinuxTabKeptAwake keeps[] = {{.posted_document = true}, {.before_unload = true}, {.download = true}};
  for (const LinuxTabKeptAwake& kept : keeps) {
    AskedWorld w;
    g_kept = kept;
    for (const DiscardReason reason : kChromesOwnDiscards) assert(!w.ChromeDiscards(reason));
    assert(g_asked == &w.contents);
    assert(w.MemorySaverTimerRearms());
    assert(w.discarding.discarded.empty());
    g_kept = {};
    assert(!w.MemorySaverTimerRearms());
    for (const DiscardReason reason : kChromesOwnDiscards) assert(w.ChromeDiscards(reason));
  }
  AskedWorld w;
  w.page.uses_web_rtc = true;
  for (const DiscardReason reason : kChromesOwnDiscards) assert(!w.ChromeDiscards(reason));
  assert(w.MemorySaverTimerRearms());
  w.page.uses_web_rtc = false;
  for (const DiscardReason reason : kChromesOwnDiscards) assert(w.ChromeDiscards(reason));
}

void AskingForSleepDiscardsAKeptPage() {
  AskedWorld w;
  g_kept = {.posted_document = true, .before_unload = true, .download = true};
  w.page.uses_web_rtc = true;
  assert(w.ChromeDiscards(DiscardReason::EXTERNAL));
}

void APageWhoseContentsAreGoneIsNotAsked() {
  AskedWorld w;
  g_kept = {.download = true};
  w.page.web_contents = nullptr;
  assert(w.ChromeDiscards(DiscardReason::PROACTIVE));
  assert(!w.MemorySaverTimerRearms());
  assert(g_asked == nullptr);
}

void SleepCallsReportTheSameCodesWithTheHookSet() {
  using R = policies::CannotDiscardReason;
  AskedWorld w;
  g_kept = {.posted_document = true, .before_unload = true};
  assert(Codes(SleepLinuxTabIfHidden(&w.contents, 60, g_kept)) == (std::vector<int>{100, 101}));
  assert(Codes(SleepLinuxTabIfUnused(&w.contents, 60, g_kept)) == (std::vector<int>{100, 101}));
  w.eligibility.result = policies::CanDiscardResult::kProtected;
  w.eligibility.reasons = {R::kFormInteractions};
  assert(Codes(SleepLinuxTabIfHidden(&w.contents, 60, g_kept)) == (std::vector<int>{100, 101, 26}));
  assert(Codes(SleepLinuxTabIfUnused(&w.contents, 60, g_kept)) == (std::vector<int>{100, 101, 26}));
  assert(w.discarding.discarded.empty());
  assert(!w.ChromeDiscards(DiscardReason::FROZEN_WITH_GROWING_MEMORY));
}

std::vector<int> Answered(std::string_view name, content::WebContents* contents) {
  auto answer = AnswerLinuxSleepCall(name, contents, base::DictValue().Set("seconds", base::Value(90)));
  assert(answer && answer->Find("keptBy") && answer->Find("keptBy")->is_list());
  return Codes(answer->Find("keptBy")->GetList());
}

void TheAppsSleepCallsKeepWhatTheHookKeeps() {
  using R = policies::CannotDiscardReason;
  for (const std::string_view name : {"sleepIfHidden", "sleepIfUnused"}) {
    AskedWorld w;
    g_kept = {.posted_document = true, .before_unload = true, .download = true};
    assert(Answered(name, &w.contents) == (std::vector<int>{100, 101, 102}));
    assert(g_asked == &w.contents && w.eligibility.asked_seconds == 90);
    g_kept = {};
    w.page.uses_web_rtc = true;
    assert(Answered(name, &w.contents) == (std::vector<int>{104}));
    w.page.uses_web_rtc = false;
    assert(w.discarding.discarded.empty());
    assert(Answered(name, &w.contents).empty());
    assert(w.discarding.discarded.size() == 1);
  }
  AskedWorld w;
  w.eligibility.result = policies::CanDiscardResult::kProtected;
  w.eligibility.reasons = {R::kNotificationsEnabled};
  assert(Answered("sleepIfHidden", &w.contents) == (std::vector<int>{13}));
  assert(Answered("sleepIfUnused", &w.contents) == (std::vector<int>{kLinuxSleptPastSoftKeeps}));
  assert(!AnswerLinuxSleepCall("discard", &w.contents, base::DictValue()));
}

void UnusedPassesOnlySoftKeeps() {
  using R = policies::CannotDiscardReason;
  {
    World w;
    w.eligibility.result = policies::CanDiscardResult::kProtected;
    w.eligibility.reasons = {R::kNotificationsEnabled, R::kBackgroundActivity, R::kPinnedTab};
    assert(Codes(SleepLinuxTabIfHidden(&w.contents, 60)) == (std::vector<int>{13, 25, 23}));
    assert(w.discarding.discarded.empty());
    assert(Codes(SleepLinuxTabIfUnused(&w.contents, 60, {})) == (std::vector<int>{kLinuxSleptPastSoftKeeps}));
    assert(w.discarding.discarded.size() == 1 && w.discarding.reasons[0] == policies::DiscardEligibilityPolicy::DiscardReason::EXTERNAL);
  }
  {
    World w;
    w.eligibility.result = policies::CanDiscardResult::kProtected;
    w.eligibility.reasons = {R::kNotificationsEnabled, R::kFormInteractions};
    assert(Codes(SleepLinuxTabIfUnused(&w.contents, 60, {})) == (std::vector<int>{13, 26}));
    w.eligibility.reasons = {R::kBackgroundActivity};
    assert(Codes(SleepLinuxTabIfUnused(&w.contents, 60, {.before_unload = true})) == (std::vector<int>{101, 25}));
    w.eligibility.reasons = {R::kVisible};
    assert(Codes(SleepLinuxTabIfUnused(&w.contents, 60, {})) == (std::vector<int>{3}));
    assert(w.discarding.discarded.empty());
  }
  {
    World w;
    w.eligibility.result = policies::CanDiscardResult::kProtected;
    w.eligibility.reasons = {R::kNotificationsEnabled};
    w.discarding.succeed = false;
    assert(Codes(SleepLinuxTabIfUnused(&w.contents, 60, {})) == (std::vector<int>{13}));
  }
  {
    World w;
    assert(Codes(SleepLinuxTabIfUnused(&w.contents, 60, {})).empty());
    assert(w.discarding.reasons[0] == policies::DiscardEligibilityPolicy::DiscardReason::PROACTIVE);
  }
}

}

int main() {
  ParsesHiddenTime();
  SleepsAnEligibleTab();
  AnAsleepTabIsNeverAFreshSleep();
  ReportsWhatKeptIt();
  UnavailableWithoutChrome();
  HardKeepsRefuseEvenWhenChromeWouldSleep();
  ALiveWebRTCPeerKeepsTheTabUntilItCloses();
  ChromesOwnDiscardsSpareEveryKeptPage();
  AskingForSleepDiscardsAKeptPage();
  APageWhoseContentsAreGoneIsNotAsked();
  SleepCallsReportTheSameCodesWithTheHookSet();
  TheAppsSleepCallsKeepWhatTheHookKeeps();
  UnusedPassesOnlySoftKeeps();
  std::puts("tab sleep scenarios passed");
}
