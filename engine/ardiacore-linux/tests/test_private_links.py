import pathlib
import shutil
import subprocess
import tempfile
import unittest

from support import method, ROOT

HOST = ROOT / 'src/ardia/linux/ac_linux_host.cc'


HOOK_FAKES = r'''
#include <cassert>
#include <cstdio>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>
struct Sink { template <class T> Sink operator<<(const T&) const { return {}; } };
#define LOG(level) Sink()
struct Profile {
  std::string name;
  Profile* original = this;
  Profile* GetOriginalProfile() { return original; }
};
namespace content {
struct WebContents {
  Profile* profile = nullptr;
  Profile* GetBrowserContext() const { return profile; }
};
}
Profile* ProfileOf(Profile* context) { return context; }
struct GURL {
  std::string value;
  bool is_valid() const { return !value.empty(); }
  const std::string& spec() const { return value; }
};
namespace base {
struct DictValue {
  std::map<std::string, std::string> values;
  DictValue Set(const std::string& key, const std::string& value) && { values[key] = value; return std::move(*this); }
};
}
namespace ardiacore {
inline std::optional<std::string> LinuxProfileName(Profile* profile) {
  if (!profile || profile->name.empty()) return std::nullopt;
  return profile->name;
}
}
struct TabBinding {
  content::WebContents* contents_ = nullptr;
  bool page_ = true;
  std::vector<std::pair<std::string, base::DictValue>> reported;
  content::WebContents* contents() const { return contents_; }
  bool page() const { return page_; }
  void ReportPresentation(const std::string& name, base::DictValue data) { reported.emplace_back(name, std::move(data)); }
};
struct ShellHostView {
  std::map<int, std::unique_ptr<TabBinding>> bindings_;
  Profile* page = nullptr;
  Profile* page_profile() { return page; }
  bool OpenPrivateLink(content::WebContents* contents, const GURL& url);
};
std::map<int, ShellHostView*>& Hosts() {
  static std::map<int, ShellHostView*> hosts;
  return hosts;
}
bool (*g_ardia_linux_off_the_record_navigation)(content::WebContents*, const GURL&) = nullptr;
'''

HOOK_SCENARIO = r'''
void Install() {
HOOK_BODY
}
int main() {
  Install();
  content::WebContents tab, other, unbound;
  Profile work{"work"};
  Profile home{"home"};
  Profile otr{"work-otr", &work};
  tab.profile = &work;
  other.profile = &otr;
  ShellHostView first, second;
  first.page = &home;
  second.page = &otr;
  auto a = std::make_unique<TabBinding>();
  a->contents_ = &tab;
  TabBinding* opened = a.get();
  first.bindings_[1] = std::move(a);
  auto b = std::make_unique<TabBinding>();
  b->contents_ = &other;
  b->page_ = false;
  TabBinding* pageless = b.get();
  second.bindings_[2] = std::move(b);
  Hosts()[1] = &first;
  Hosts()[2] = &second;
  assert(!g_ardia_linux_off_the_record_navigation(nullptr, GURL{"https://a.test/"}));
  assert(!g_ardia_linux_off_the_record_navigation(&tab, GURL{}));
  assert(g_ardia_linux_off_the_record_navigation(&tab, GURL{"https://a.test/"}));
  assert(opened->reported.size() == 1 && opened->reported[0].first == "openWindow");
  assert(opened->reported[0].second.values["disposition"] == "incognito");
  assert(opened->reported[0].second.values["profile"] == "work");
  assert(opened->reported[0].second.values["url"] == "https://a.test/");
  assert(g_ardia_linux_off_the_record_navigation(&other, GURL{"https://b.test/"}));
  assert(pageless->reported.empty());
  assert(g_ardia_linux_off_the_record_navigation(&unbound, GURL{"https://c.test/"}));
  assert(opened->reported.size() == 1);
  std::puts("private_link_hook=ok");
  return 0;
}
'''

APP_HOST = ROOT / 'src/ardia/linux/ac_linux_app_host.cc'

APP_FAKES = r'''
#include <cassert>
#include <cstdio>
#include <map>
#include <string>
#include <utility>
#include <vector>
struct GURL {
  std::string value;
  bool is_valid() const { return !value.empty(); }
  const std::string& spec() const { return value; }
};
struct Context {
  bool off_the_record = false;
  bool IsOffTheRecord() const { return off_the_record; }
};
struct AppTabObserver;
namespace content {
struct WebContents {
  Context* context = nullptr;
  AppTabObserver* observer = nullptr;
  Context* GetBrowserContext() const { return context; }
};
}
namespace base {
struct ListValue {
  std::string joined;
  ListValue&& Append(const std::string& value) && { joined += "[" + value + "]"; return std::move(*this); }
};
struct DictValue {
  std::map<std::string, std::string> values;
  DictValue&& Set(const std::string& key, const std::string& value) && { values[key] = value; return std::move(*this); }
  DictValue&& Set(const std::string& key, const char* value) && { values[key] = value; return std::move(*this); }
  DictValue&& Set(const std::string& key, bool value) && { values[key] = value ? "true" : "false"; return std::move(*this); }
  DictValue&& Set(const std::string& key, ListValue&& value) && { values[key] = value.joined; return std::move(*this); }
};
}
using Sent = std::vector<std::pair<std::string, base::DictValue>>;
struct AppTabObserver {
  std::string key_;
  Sent sent{};
  static AppTabObserver* FromWebContents(content::WebContents* contents) { return contents->observer; }
  const std::string& key() const { return key_; }
  void Send(const std::string& name, base::DictValue data) { sent.emplace_back(name, std::move(data)); }
};
struct Host {
  Sent emitted;
  void Emit(const std::string& topic, base::DictValue payload) { emitted.emplace_back(topic, std::move(payload)); }
'''

APP_SCENARIO = r'''
};
int main() {
  Context regular, private_session{true};
  AppTabObserver tab{"tab-1"}, unkeyed;
  content::WebContents page{&regular, &tab}, quiet{&private_session, &tab}, popup{&regular, nullptr}, unbound{&regular, &unkeyed};
  Host host;
  assert(!host.OpenLinkPrivately(nullptr, GURL{"https://a.test/"}));
  assert(!host.OpenLinkPrivately(&page, GURL{}));
  assert(!host.OpenLinkPrivately(&quiet, GURL{"https://a.test/"}));
  assert(tab.sent.empty() && host.emitted.empty());
  assert(host.OpenLinkPrivately(&page, GURL{"https://a.test/"}));
  assert(host.emitted.empty() && tab.sent.size() == 1 && tab.sent[0].first == "openWindow");
  assert((tab.sent[0].second.values == std::map<std::string, std::string>{
      {"url", "https://a.test/"}, {"disposition", "incognito"}, {"userGesture", "true"}}));
  for (content::WebContents* source : {&popup, &unbound}) {
    host.emitted.clear();
    assert(host.OpenLinkPrivately(source, GURL{"https://b.test/"}));
    assert(host.emitted.size() == 1 && host.emitted[0].first == "bridge");
    assert((host.emitted[0].second.values == std::map<std::string, std::string>{
        {"event", "openWindow"}, {"private", "true"}, {"urls", "[https://b.test/]"}}));
  }
  assert(tab.sent.size() == 1 && unkeyed.sent.empty());
  std::puts("app_private_link=ok");
  return 0;
}
'''


def compile_and_run(test, code):
    compiler = shutil.which('clang++') or shutil.which('c++')
    if compiler is None:
        test.skipTest('C++ compiler is unavailable')
    with tempfile.TemporaryDirectory(prefix='ardia-private-link-') as scratch:
        root = pathlib.Path(scratch)
        (root / 'hook.cc').write_text(code)
        built = subprocess.run([compiler, '-std=c++20', '-Wall', '-Wextra', '-Werror', '-Wno-unused-parameter',
                                '-fsanitize=address,undefined', str(root / 'hook.cc'), '-o', str(root / 'hook')],
                               capture_output=True, text=True, timeout=120)
        test.assertEqual(built.returncode, 0, built.stdout + built.stderr)
        ran = subprocess.run([str(root / 'hook')], capture_output=True, text=True, timeout=20)
        test.assertEqual(ran.returncode, 0, ran.stdout + ran.stderr)
        return ran.stdout


class AppHostPrivateLinkTests(unittest.TestCase):
    def setUp(self):
        self.host = APP_HOST.read_text()

    def test_the_host_takes_the_hook_only_while_the_app_runs(self):
        start = self.host[self.host.index('  bool StartLibrary('):self.host.index('    if (!browser_observation_.IsObserving()) {')]
        self.assertIn('g_ardia_linux_off_the_record_navigation = [](content::WebContents* contents,', start)
        self.assertIn('return TheHost().OpenLinkPrivately(contents, url);', start)
        self.assertEqual(self.host.count('g_ardia_linux_off_the_record_navigation = nullptr;'), 2)

    def test_a_private_link_goes_to_the_app_through_its_tab_and_never_into_a_window_of_chromiums(self):
        opened = method(self.host, '  bool OpenLinkPrivately(content::WebContents* contents, const GURL& url) {')
        self.assertIn('app_private_link=ok', compile_and_run(self, APP_FAKES + opened + APP_SCENARIO))


class PrivateLinkHookTests(unittest.TestCase):
    def setUp(self):
        self.host = HOST.read_text()
        self.hook = self.host[self.host.index('g_ardia_linux_off_the_record_navigation = [](content::WebContents* contents, const GURL& url) {'):]
        self.hook = self.hook[:self.hook.index('\n  };\n') + len('\n  };')]

    def test_the_hook_opens_through_the_tab_that_owns_the_link_and_refuses_anything_else(self):
        opened = method(self.host, '  bool OpenPrivateLink(content::WebContents* contents, const GURL& url) {').replace(
            '  bool OpenPrivateLink(', 'bool ShellHostView::OpenPrivateLink(', 1)
        code = HOOK_FAKES + opened + HOOK_SCENARIO.replace('HOOK_BODY', self.hook)
        self.assertIn('private_link_hook=ok', compile_and_run(self, code))


if __name__ == '__main__':
    unittest.main()
