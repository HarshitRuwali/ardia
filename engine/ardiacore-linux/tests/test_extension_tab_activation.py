import pathlib
import tempfile
import unittest

from support import REPO, LINUX, compile_and_run

WAITS = r"""
#include <cassert>
#include <cstdint>
#include <cstdio>
#include <functional>
#include <map>
#include <string>
#include <utility>
#include <vector>
namespace base {
struct OnceClosure {
  OnceClosure() = default;
  explicit OnceClosure(std::function<void()> run) : run_(std::move(run)) {}
  explicit operator bool() const { return static_cast<bool>(run_); }
  void Run() && { auto run = std::exchange(run_, nullptr); run(); }
  std::function<void()> run_;
};
}
struct Host {
  std::map<uint64_t, std::pair<std::string, base::OnceClosure>> extension_tab_shows_;
WAIT_METHODS
};
int main() {
  Host host;
  std::vector<std::string> done;
  auto wait = [&](uint64_t id, std::string key, std::string name) {
    host.extension_tab_shows_.emplace(id, std::make_pair(key, base::OnceClosure([&done, name] { done.push_back(name); })));
  };
  wait(1, "tab", "first");
  wait(2, "tab", "second");
  wait(3, "other", "other");
  wait(4, "tab", "highlight");
  host.extension_tab_shows_[4].second = base::OnceClosure();
  host.ExpireExtensionTabShow(1);
  assert((done == std::vector<std::string>{"first"}));
  host.ExpireExtensionTabShow(1);
  host.FinishExtensionTabShows("tab");
  assert((done == std::vector<std::string>{"first", "second"}));
  host.ExpireExtensionTabShow(2);
  assert(done.size() == 2 && host.extension_tab_shows_.size() == 1);
  std::puts("ok");
}
"""

WANTED = r"""
#include <cassert>
#include <cstdint>
#include <cstdio>
#include <map>
#include <string>
#include <utility>
namespace base { struct OnceClosure {}; }
struct HostedBrowser {
  std::string shown;
  uint64_t extension_tab_show = 0;
};
struct Host {
  std::map<uint64_t, std::pair<std::string, base::OnceClosure>> extension_tab_shows_;
WANTED_METHOD
};
int main() {
  Host host;
  HostedBrowser window{"A", 0};
  assert(host.ExtensionTabWanted(window) == "A");
  host.extension_tab_shows_.emplace(1, std::make_pair(std::string("B"), base::OnceClosure()));
  window.extension_tab_show = 1;
  assert(host.ExtensionTabWanted(window) == "B");
  assert(host.ExtensionTabWanted(window) != "A");
  host.extension_tab_shows_.emplace(2, std::make_pair(std::string("A"), base::OnceClosure()));
  window.extension_tab_show = 2;
  assert(host.ExtensionTabWanted(window) == "A");
  host.extension_tab_shows_.erase(2);
  host.extension_tab_shows_.erase(1);
  assert(host.ExtensionTabWanted(window) == "A");
  window.shown = "B";
  assert(host.ExtensionTabWanted(window) == "B");
  HostedBrowser other{"C", 1};
  host.extension_tab_shows_.emplace(1, std::make_pair(std::string("B"), base::OnceClosure()));
  assert(host.ExtensionTabWanted(other) == "B");
  host.extension_tab_shows_.erase(1);
  assert(host.ExtensionTabWanted(other) == "C");
  std::puts("ok");
}
"""


def body(text, start, end):
    begin = text.index(start)
    return text[begin:text.index(end, begin + len(start))]


class ExtensionTabActivationTests(unittest.TestCase):
    host = (LINUX / 'ac_linux_app_host.cc').read_text()
    patch = (REPO / 'engine/patches/chromium-extension-tab-activation.patch').read_text()

    def test_the_host_takes_the_hook_only_while_the_app_runs(self):
        start = body(self.host, '  bool StartLibrary(', '    if (!browser_observation_.IsObserving()) {')
        self.assertIn('return TheHost().ShowTabForExtension(contents, std::move(shown));', start)
        self.assertEqual(self.host.count('g_ardia_show_tab_for_extension = nullptr;'), 2)

    def test_a_tab_off_screen_asks_the_app_and_answers_once_shown(self):
        request = body(self.host, '  bool ShowTabForExtension(', '  void ExpireExtensionTabShow(')
        self.assertIn('ExtensionTabWanted(found->second) == observer->key() ||\n        !ui_task_runner_) {\n      return false;', request)
        self.assertIn('extension_tab_shows_.emplace(id, std::make_pair(key, std::move(shown)));\n    found->second.extension_tab_show = id;', request)
        self.assertIn('.Set("event", "activation")\n                       .Set("key", key)\n                       .Set("reason", "extension"));', request)
        self.assertIn('&LinuxAppHost::ExpireExtensionTabShow,\n                       weak_factory_.GetWeakPtr(), id),', request)
        show = body(self.host, '  base::DictValue ShowTab(const base::DictValue& args, uint64_t parent) {', '  base::DictValue CloseTab(')
        self.assertTrue(show.rstrip().endswith('FinishExtensionTabShows(key);\n    return OkDict();\n  }'))
        stopping = body(self.host, '  void StopWatchingBrowsers() {', '  void SetEventSink(')
        self.assertIn('std::exchange(extension_tab_shows_, {})', stopping)

    def test_each_request_times_out_alone_and_a_show_finishes_every_request_for_its_tab(self):
        methods = body(self.host, '  void ExpireExtensionTabShow(uint64_t id) {', '  Browser* OwnerOf(')
        with tempfile.TemporaryDirectory(prefix='ardia-extension-tab-shows-') as directory:
            source = pathlib.Path(directory) / 'waits.cc'
            source.write_text(WAITS.replace('WAIT_METHODS', methods))
            self.assertEqual(compile_and_run(self, 'extension-tab-shows', [source]), 'ok\n')

    def test_a_request_back_to_the_shown_tab_counts_while_a_switch_away_is_pending(self):
        wanted = body(self.host, '  const std::string& ExtensionTabWanted(', '  bool ShowTabForExtension(')
        with tempfile.TemporaryDirectory(prefix='ardia-extension-tab-wanted-') as directory:
            source = pathlib.Path(directory) / 'wanted.cc'
            source.write_text(WANTED.replace('WANTED_METHOD', wanted))
            self.assertEqual(compile_and_run(self, 'extension-tab-wanted', [source]), 'ok\n')

    def test_the_patch_hooks_update_and_highlight_on_linux_only(self):
        series = (REPO / 'engine/patches/series').read_text().splitlines()
        self.assertEqual(series[series.index('chromium chromium-extension-tab-opener.patch') + 1],
                         'chromium chromium-extension-tab-activation.patch linux')
        update = self.patch[self.patch.index('TabsUpdateFunction::Run()'):]
        self.assertIn('+       params->update_properties.highlighted.value_or(false))) {', update)
        self.assertIn('+          FROM_HERE, std::move(respond), base::Seconds(1));\n+      return RespondLater();', update)
        highlight = self.patch[self.patch.index('TabsHighlightFunction::Run()'):self.patch.index('TabsUpdateFunction::Run()')]
        self.assertIn('+    g_ardia_show_tab_for_extension(active_tab->GetContents(),', highlight)


if __name__ == '__main__':
    unittest.main()
