#ifndef ARDIA_DESKTOP_AC_DESKTOP_ACTION_SCOPE_POLICY_H_
#define ARDIA_DESKTOP_AC_DESKTOP_ACTION_SCOPE_POLICY_H_

#include <climits>
#include <cstddef>
#include <optional>
#include <string>
#include <string_view>

namespace ardia::desktop_action_scope {

inline constexpr int kDefaultScope = -1;
inline constexpr int kNoWindow = -1;
inline constexpr size_t kMaxSvgBytes = 256 * 1024;

inline std::optional<int> WindowScope(int window_id) {
  if (window_id < 0 || window_id == INT_MAX) {
    return std::nullopt;
  }
  return -2 - window_id;
}

inline bool IsWindowScope(int scope) {
  return scope < kDefaultScope;
}

inline bool IsTabScope(int scope) {
  return scope > kDefaultScope;
}

inline int WindowIdOfScope(int scope) {
  return -2 - scope;
}

template <class Map>
bool HasWindowValues(const Map& map) {
  return !map.empty() && IsWindowScope(map.begin()->first);
}

template <class WindowOfTab>
std::optional<int> WindowScopeOfTab(int scope, WindowOfTab&& window_of_tab) {
  return IsTabScope(scope) ? WindowScope(window_of_tab(scope)) : std::nullopt;
}

template <class Map, class WindowOfTab>
const typename Map::mapped_type* Find(const Map& map, int scope, WindowOfTab&& window_of_tab) {
  if (auto found = map.find(scope); found != map.end()) {
    return &found->second;
  }
  if (HasWindowValues(map)) {
    if (std::optional<int> window = WindowScopeOfTab(scope, window_of_tab)) {
      if (auto found = map.find(*window); found != map.end()) {
        return &found->second;
      }
    }
  }
  if (scope == kDefaultScope) {
    return nullptr;
  }
  auto found = map.find(kDefaultScope);
  return found != map.end() ? &found->second : nullptr;
}

template <class Map, class WindowOfTab>
bool HasSpecificValue(const Map& map, int scope, WindowOfTab&& window_of_tab) {
  const auto* value = Find(map, scope, window_of_tab);
  if (!value) {
    return false;
  }
  auto fallback = map.find(kDefaultScope);
  return scope == kDefaultScope || fallback == map.end() || value != &fallback->second;
}

template <class IconMap, class SvgMap, class WindowOfTab>
const std::string* EffectiveSvg(const IconMap& icons, const SvgMap& svgs, int scope, WindowOfTab&& window_of_tab) {
  if (svgs.empty()) {
    return nullptr;
  }
  bool decided = false;
  const std::string* svg = nullptr;
  auto consult = [&](int link) {
    if (auto found = svgs.find(link); found != svgs.end()) {
      svg = &found->second;
      decided = true;
    } else if (icons.find(link) != icons.end()) {
      decided = true;
    }
  };
  consult(scope);
  if (!decided && (HasWindowValues(icons) || HasWindowValues(svgs))) {
    if (std::optional<int> window = WindowScopeOfTab(scope, window_of_tab)) {
      consult(*window);
    }
  }
  if (!decided && scope != kDefaultScope) {
    consult(kDefaultScope);
  }
  return svg;
}

inline bool IsSvgMarkup(std::string_view markup) {
  if (markup.empty() || markup.size() > kMaxSvgBytes) {
    return false;
  }
  constexpr std::string_view kTag = "<svg";
  for (size_t at = 0; at + kTag.size() <= markup.size(); ++at) {
    bool same = true;
    for (size_t i = 0; i < kTag.size() && same; ++i) {
      char c = markup[at + i];
      if (c >= 'A' && c <= 'Z') {
        c = static_cast<char>(c - 'A' + 'a');
      }
      same = c == kTag[i];
    }
    if (same) {
      return true;
    }
  }
  return false;
}

inline std::string Base64(std::string_view bytes) {
  static constexpr char kAlphabet[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
  std::string out;
  out.reserve((bytes.size() + 2) / 3 * 4);
  size_t i = 0;
  for (; i + 2 < bytes.size(); i += 3) {
    const unsigned value = (static_cast<unsigned char>(bytes[i]) << 16) |
                           (static_cast<unsigned char>(bytes[i + 1]) << 8) | static_cast<unsigned char>(bytes[i + 2]);
    out += kAlphabet[(value >> 18) & 63];
    out += kAlphabet[(value >> 12) & 63];
    out += kAlphabet[(value >> 6) & 63];
    out += kAlphabet[value & 63];
  }
  if (i + 1 == bytes.size()) {
    const unsigned value = static_cast<unsigned char>(bytes[i]) << 16;
    out += kAlphabet[(value >> 18) & 63];
    out += kAlphabet[(value >> 12) & 63];
    out += "==";
  } else if (i + 2 == bytes.size()) {
    const unsigned value = (static_cast<unsigned char>(bytes[i]) << 16) | (static_cast<unsigned char>(bytes[i + 1]) << 8);
    out += kAlphabet[(value >> 18) & 63];
    out += kAlphabet[(value >> 12) & 63];
    out += kAlphabet[(value >> 6) & 63];
    out += '=';
  }
  return out;
}

inline std::string SvgDataUrl(std::string_view markup) {
  return IsSvgMarkup(markup) ? "data:image/svg+xml;base64," + Base64(markup) : std::string();
}

}

#endif
