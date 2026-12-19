import unittest

from support import REPO, LINUX


def body(text, start, end):
    begin = text.index(start)
    return text[begin:text.index(end, begin + len(start))]


class ExtensionTabActivationTests(unittest.TestCase):
    host = (LINUX / 'ac_linux_app_host.cc').read_text()
    patch = (REPO / 'engine/patches/chromium-extension-tab-activation.patch').read_text()

    def test_the_host_takes_the_hook_only_while_the_app_runs(self):
        start = body(self.host, '  bool StartLibrary(', '    if (!browser_observation_.IsObserving()) {')
        self.assertIn('return TheHost().ShowTabForExtension(contents, std::move(shown));', start)
        self.assertNotIn('g_ardia_show_tab_for_extension', body(self.host, '  void Prepare() {', '  bool StartLibrary('))
        self.assertEqual(self.host.count('g_ardia_show_tab_for_extension = nullptr;'), 2)

    def test_a_tab_off_screen_asks_the_app_and_answers_once_shown(self):
        request = body(self.host, '  bool ShowTabForExtension(', '  void FinishExtensionTabShows(')
        self.assertIn('found->second.shown == observer->key() || !ui_task_runner_) {\n      return false;', request)
        self.assertIn('observer->Send("activation",\n                   base::DictValue().Set("reason", "extension"));', request)
        self.assertIn('&LinuxAppHost::FinishExtensionTabShows,', request)
        show = body(self.host, '  base::DictValue ShowTab(const base::DictValue& args, uint64_t parent) {', '  base::DictValue CloseTab(')
        self.assertTrue(show.rstrip().endswith('FinishExtensionTabShows(key);\n    return OkDict();\n  }'))
        stopping = body(self.host, '  void StopWatchingBrowsers() {', '  void SetEventSink(')
        self.assertIn('std::exchange(extension_tab_shows_, {})', stopping)

    def test_the_patch_hooks_update_and_highlight_on_linux_only(self):
        series = (REPO / 'engine/patches/series').read_text().splitlines()
        self.assertEqual(series[series.index('chromium chromium-extension-tab-opener.patch') + 1],
                         'chromium chromium-extension-tab-activation.patch linux')
        update = self.patch[self.patch.index('TabsUpdateFunction::Run()'):]
        self.assertIn('+       params->update_properties.highlighted.value_or(false))) {', update)
        self.assertIn('+          FROM_HERE, std::move(respond), base::Seconds(1));\n+      return RespondLater();', update)
        highlight = self.patch[self.patch.index('TabsHighlightFunction::Run()'):self.patch.index('TabsUpdateFunction::Run()')]
        self.assertIn('+    g_ardia_show_tab_for_extension(active_tab->GetContents(),', highlight)
        self.assertIn('"activation" => events.push(EngineEvent::ActivationRequested {',
                      (REPO / 'crates/ardia-engine/src/desktop.rs').read_text())


if __name__ == '__main__':
    unittest.main()
