#include <climits>
#include <iostream>
#include <map>
#include <string>
#include <string_view>

#include "ardia/desktop/ac_desktop_action_scope_policy.h"

namespace scope = ardia::desktop_action_scope;

namespace {

int failures = 0;

void Expect(bool ok, std::string_view what, int line) {
  if (ok) return;
  ++failures;
  std::cerr << "action_scope_test.cc:" << line << ": expected " << what << "\n";
}

#define EXPECT(condition) Expect((condition), #condition, __LINE__)

constexpr int kWindowA = 7;
constexpr int kWindowB = 9;
constexpr int kTabInA = 101;
constexpr int kOtherTabInA = 102;
constexpr int kTabInB = 201;
constexpr int kLoneTab = 301;

int WindowOf(int tab) {
  if (tab == kTabInA || tab == kOtherTabInA) return kWindowA;
  if (tab == kTabInB) return kWindowB;
  return scope::kNoWindow;
}

int Window(int window_id) {
  return *scope::WindowScope(window_id);
}

std::string Value(const std::map<int, std::string>& map, int key) {
  int lookups = 0;
  const std::string* found = scope::Find(map, key, [&](int tab) {
    ++lookups;
    return WindowOf(tab);
  });
  return found ? *found : "<none>";
}

void WindowScopesStayClearOfTabsAndTheDefault() {
  EXPECT(scope::WindowScope(0) == -2);
  EXPECT(scope::WindowScope(kWindowA) == -9);
  EXPECT(!scope::WindowScope(-1));
  EXPECT(!scope::WindowScope(-2));
  EXPECT(!scope::WindowScope(INT_MAX));
  EXPECT(scope::WindowScope(INT_MAX - 1) == INT_MIN);
  EXPECT(scope::IsWindowScope(Window(kWindowA)) && !scope::IsTabScope(Window(kWindowA)));
  EXPECT(scope::IsTabScope(0) && scope::IsTabScope(kTabInA) && !scope::IsWindowScope(kTabInA));
  EXPECT(!scope::IsWindowScope(scope::kDefaultScope) && !scope::IsTabScope(scope::kDefaultScope));
  EXPECT(scope::WindowIdOfScope(Window(kWindowB)) == kWindowB);
}

void ATabTakesItsOwnValueThenItsWindowsThenTheDefault() {
  std::map<int, std::string> titles{{scope::kDefaultScope, "default"}};
  EXPECT(Value(titles, kTabInA) == "default");
  titles[Window(kWindowA)] = "window A";
  EXPECT(Value(titles, kTabInA) == "window A");
  EXPECT(Value(titles, kOtherTabInA) == "window A");
  EXPECT(Value(titles, kTabInB) == "default");
  EXPECT(Value(titles, kLoneTab) == "default");
  titles[kTabInA] = "tab";
  EXPECT(Value(titles, kTabInA) == "tab");
  EXPECT(Value(titles, kOtherTabInA) == "window A");
  EXPECT(Value(titles, Window(kWindowA)) == "window A");
  EXPECT(Value(titles, Window(kWindowB)) == "default");
  EXPECT(Value(titles, scope::kDefaultScope) == "default");
  std::map<int, std::string> empty;
  EXPECT(Value(empty, kTabInA) == "<none>");
  EXPECT(Value(empty, Window(kWindowA)) == "<none>");
}

void NoWindowValuesMeansNoWindowLookup() {
  std::map<int, std::string> titles{{scope::kDefaultScope, "default"}, {kTabInB, "tab"}};
  int lookups = 0;
  const std::string* found = scope::Find(titles, kTabInA, [&](int) {
    ++lookups;
    return kWindowA;
  });
  EXPECT(found && *found == "default");
  EXPECT(lookups == 0);
  titles[Window(kWindowB)] = "window B";
  found = scope::Find(titles, kTabInB, [&](int) {
    ++lookups;
    return kWindowB;
  });
  EXPECT(found && *found == "tab");
  EXPECT(lookups == 0);
  found = scope::Find(titles, kTabInA, [&](int) {
    ++lookups;
    return kWindowA;
  });
  EXPECT(found && *found == "default");
  EXPECT(lookups == 1);
}

void SpecificMeansTabOrWindowNotTheDefault() {
  std::map<int, std::string> badges{{scope::kDefaultScope, "all"}};
  auto specific = [&](int key) { return scope::HasSpecificValue(badges, key, WindowOf); };
  EXPECT(!specific(kTabInA));
  EXPECT(specific(scope::kDefaultScope));
  badges[Window(kWindowA)] = "A";
  EXPECT(specific(kTabInA));
  EXPECT(!specific(kTabInB));
  EXPECT(specific(Window(kWindowA)));
  EXPECT(!specific(Window(kWindowB)));
  std::map<int, std::string> no_default{{Window(kWindowA), "A"}};
  EXPECT(scope::HasSpecificValue(no_default, kTabInA, WindowOf));
  EXPECT(!scope::HasSpecificValue(no_default, kTabInB, WindowOf));
}

void TheNearestScopeWithAnIconDecidesWhetherItIsAnSvg() {
  std::map<int, int> pngs;
  std::map<int, std::string> svgs;
  auto svg = [&](int key) {
    const std::string* found = scope::EffectiveSvg(pngs, svgs, key, WindowOf);
    return found ? *found : "<png or none>";
  };
  EXPECT(svg(kTabInA) == "<png or none>");
  svgs[Window(kWindowA)] = "<svg>A</svg>";
  EXPECT(svg(kTabInA) == "<svg>A</svg>");
  EXPECT(svg(kOtherTabInA) == "<svg>A</svg>");
  EXPECT(svg(kTabInB) == "<png or none>");
  EXPECT(svg(Window(kWindowA)) == "<svg>A</svg>");
  pngs[kTabInA] = 1;
  EXPECT(svg(kTabInA) == "<png or none>");
  EXPECT(svg(kOtherTabInA) == "<svg>A</svg>");
  svgs[scope::kDefaultScope] = "<svg>all</svg>";
  EXPECT(svg(kTabInB) == "<svg>all</svg>");
  pngs[Window(kWindowB)] = 2;
  EXPECT(svg(kTabInB) == "<png or none>");
  EXPECT(svg(kLoneTab) == "<svg>all</svg>");
  pngs[scope::kDefaultScope] = 3;
  EXPECT(svg(kLoneTab) == "<svg>all</svg>");
  svgs[kTabInA] = "<svg>tab</svg>";
  EXPECT(svg(kTabInA) == "<svg>tab</svg>");
}

void OnlySvgMarkupWithinTheLimitBecomesADataUrl() {
  EXPECT(scope::IsSvgMarkup("<svg xmlns='http://www.w3.org/2000/svg'/>"));
  EXPECT(scope::IsSvgMarkup("<?xml version='1.0'?>\n<SVG width='16'></SVG>"));
  EXPECT(!scope::IsSvgMarkup(""));
  EXPECT(!scope::IsSvgMarkup("<html><body>no</body></html>"));
  EXPECT(!scope::IsSvgMarkup("<sv"));
  std::string big = "<svg>" + std::string(scope::kMaxSvgBytes, ' ');
  EXPECT(!scope::IsSvgMarkup(big));
  big.resize(scope::kMaxSvgBytes);
  EXPECT(scope::IsSvgMarkup(big));
  EXPECT(scope::SvgDataUrl("<svg/>") == "data:image/svg+xml;base64,PHN2Zy8+");
  EXPECT(scope::SvgDataUrl("<svg>") == "data:image/svg+xml;base64,PHN2Zz4=");
  EXPECT(scope::SvgDataUrl("<svg>a") == "data:image/svg+xml;base64,PHN2Zz5h");
  EXPECT(scope::SvgDataUrl("<svg>ab") == "data:image/svg+xml;base64,PHN2Zz5hYg==");
  EXPECT(scope::SvgDataUrl("<p>").empty());
  EXPECT(scope::Base64(std::string("\xff\x00\x10", 3)) == "/wAQ");
}

}

int main() {
  WindowScopesStayClearOfTabsAndTheDefault();
  ATabTakesItsOwnValueThenItsWindowsThenTheDefault();
  NoWindowValuesMeansNoWindowLookup();
  SpecificMeansTabOrWindowNotTheDefault();
  TheNearestScopeWithAnIconDecidesWhetherItIsAnSvg();
  OnlySvgMarkupWithinTheLimitBecomesADataUrl();
  if (failures) return 1;
  std::cout << "ok\n";
  return 0;
}
