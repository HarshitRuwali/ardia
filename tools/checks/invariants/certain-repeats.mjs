import assert from "node:assert/strict";
import { test } from "node:test";
import { functionBody, production, read } from "../../../scripts/lib/gpui-source.mjs";

test("a tap that only looks like a repeat still switches the sidebar (#17068)", () => {
  const client = production(read("third_party/gpui/gpui_linux/src/linux/wayland/client.rs"));
  assert.match(client, /let repeats = if repeats \{\s*gpui::NativeRepeat::WorkedOut\s*\} else \{\s*gpui::NativeRepeat::No\s*\};/, "Wayland works these repeats out from timestamps, and says so");
  const shortcut = production(read("crates/ui/src/window/held_shortcuts.rs"));
  assert.match(shortcut, /!gpui::key_certainly_repeats\(\)/);
  assert.doesNotMatch(shortcut, /\bkey_repeats\(/, "a guess must not swallow a press");
  const passedOn = functionBody(production(read("crates/ui/src/window/app_shortcuts.rs")), "pass_on");
  assert.match(passedOn, /view\.run_shortcut\(/, "a shortcut from another Ardia window is a shortcut too");
  assert.doesNotMatch(passedOn, /view\.run_command\(/);
});
