#include <cstdio>
#include <deque>
#include <set>
#include <string>
#include <tuple>
#include <vector>

#include "third_party/blink/renderer/core/html/forms/form_controller.h"

namespace blink {

FormController& Document::EnsureFormController() {
  if (!form_controller) form_controller = MakeGarbageCollected<FormController>(*this);
  return *form_controller;
}

namespace {

enum class Is { kPlain, kReadonly, kDisabled, kNotKept, kLateElement };

struct FieldSpec {
  const char* name;
  bool in_form = false;
  Is is = Is::kPlain;
};
struct Layout {
  const char* name;
  std::vector<FieldSpec> fields;
};

struct Input : HTMLFormControlElementWithState {
  std::string value;
  FormControlState SaveFormControlState() const override {
    return value.empty() && !edited ? FormControlState() : FormControlState(String(value));
  }
  void RestoreFormControlState(const FormControlState& state) override { value = state[0].text(); }
};
struct CustomField : HTMLElement, ElementInternals {
  std::string value;
  const HTMLElement& Target() const override { return *this; }
  const HTMLElement& ToHTMLElement() const override { return *this; }
  HTMLElement& ToHTMLElement() override { return *this; }
  bool IsElementInternals() const override { return true; }
  FormControlState SaveFormControlState() const override {
    return value.empty() && !focused ? FormControlState() : FormControlState(String(value));
  }
  void RestoreFormControlState(const FormControlState& state) override { value = state[0].text(); }
};

struct TestPage {
  TestPage(const Layout& layout, const Vector<String>& state, bool locked = true) : layout(layout), locked(locked) {
    if (state.size()) document.EnsureFormController().SetStateForNewControls(state);
    fields.resize(layout.fields.size());
    kept = Report();
    document.frame.client.report = [this] {
      kept = Report();
      ++reports;
    };
  }
  bool IsLate(size_t i) const { return layout.fields[i].is == Is::kLateElement; }
  void ParseNext() {
    const bool form = layout.fields[parsed].in_form;
    do {
      const size_t i = parsed++;
      if (IsLate(i) && !defined) continue;
      Add(i);
      document.EnsureFormController().RestoreControlStateFor(*fields[i]);
    } while (form && parsed < fields.size() && layout.fields[parsed].in_form);
  }
  void Add(size_t i) {
    const FieldSpec& spec = layout.fields[i];
    ListedElement* control;
    HTMLElement* element;
    if (IsLate(i)) {
      auto* field = new CustomField;
      control = field, element = field;
    } else {
      auto* field = new Input;
      control = field, element = field;
    }
    control->name = AtomicString(spec.name);
    control->kept = spec.is != Is::kNotKept;
    element->readonly = locked && spec.is == Is::kReadonly;
    element->disabled = locked && spec.is == Is::kDisabled;
    element->document = &document;
    if (spec.in_form) {
      if (!form) {
        form = new HTMLFormElement;
        form->document = &document;
      }
      control->form = form;
      form->controls.push_back(control);
    }
    fields[i] = control;
    document.elements.clear();
    if (form) document.elements.push_back(form);
    for (ListedElement* field : fields) {
      if (field) document.elements.push_back(&field->ToHTMLElement());
    }
    document.EnsureFormController().InvalidateStatefulFormControlList();
  }
  void Define() {
    defined = true;
    for (size_t i = 0; i < parsed; ++i) {
      if (!IsLate(i) || fields[i]) continue;
      Add(i);
      document.EnsureFormController().RestoreControlStateOnUpgrade(*fields[i]);
    }
  }
  void Finish() {
    document.finished = true;
    if (document.form_controller && document.form_controller->HasControlStates()) {
      document.form_controller->ScheduleRestore();
    }
  }
  static void Run(std::vector<std::function<void()>>& queue) {
    auto tasks = std::move(queue);
    queue.clear();
    for (auto& task : tasks) task();
  }
  void RunTasks() { Run(document.runner.tasks); }
  void RunReports() { Run(document.reports.tasks); }
  void TenSecondsLater() { Run(document.reports.late); }
  void Load() { document.EnsureFormController().RestoreImmediately(); }
  void Changed() {
#if defined(PATCHED)
    document.EnsureFormController().ControlChanged();
#endif
  }
  std::string& Value(size_t i) {
    auto* input = dynamic_cast<Input*>(fields[i]);
    return input ? input->value : dynamic_cast<CustomField*>(fields[i])->value;
  }
  void Script(size_t i, const std::string& value) {
    Value(i) = value;
    Changed();
  }
  void User(size_t i, const std::string& value) {
    Script(i, value);
    if (auto* input = dynamic_cast<Input*>(fields[i])) {
      input->edited = true;
    } else {
      fields[i]->ToHTMLElement().focused = true;
    }
  }
  void SetVisible(bool visible) {
    document.visible = visible;
    const auto observers = document.page.observers;
    for (PageVisibilityObserver* observer : observers) observer->PageVisibilityChanged();
  }
  void Blur(size_t i) {
    if (IsLate(i)) fields[i]->ToHTMLElement().focused = false;
  }
  void Insert(size_t at, const char* name, const std::string& value) {
    auto* field = new Input;
    field->name = AtomicString(name);
    field->value = value;
    field->document = &document;
    document.elements.insert(document.elements.begin() + at, field);
    document.EnsureFormController().InvalidateStatefulFormControlList();
    Changed();
  }
  void Remove(size_t at) {
    document.elements.erase(document.elements.begin() + at);
    document.EnsureFormController().InvalidateStatefulFormControlList();
  }
  Vector<String> Report() { return document.EnsureFormController().ControlStates()->ToStateVector(); }
  std::vector<std::string> Open() {
    while (parsed < fields.size()) ParseNext();
    Finish();
    RunTasks();
    Load();
    Define();
    std::vector<std::string> values;
    for (size_t i = 0; i < fields.size(); ++i) values.push_back(Value(i));
    return values;
  }

  const Layout& layout;
  bool locked;
  Document document;
  HTMLFormElement* form = nullptr;
  std::vector<ListedElement*> fields;
  size_t parsed = 0;
  bool defined = false;
  Vector<String> kept;
  int reports = 0;
};

struct Step {
  char kind;
  size_t field = 0;
};
struct Model {
  size_t parsed = 0;
  bool finished = false;
  bool restored = false;
  bool defined = false;
  bool loaded = false;
  bool old = false;
  size_t defined_at = 0;
  std::vector<std::string> values;
  std::vector<bool> edited;
  std::vector<bool> settled;
  auto Key() const { return std::tie(parsed, finished, restored, defined, loaded, old, defined_at, values, edited, settled); }
  bool operator<(const Model& other) const { return Key() < other.Key(); }
};

struct Tally {
  int states = 0;
  int wrong = 0;
  int late = 0;
};

void Walk(const Layout& layout, unsigned typed, Tally& tally) {
  const size_t count = layout.fields.size();
  TestPage first(layout, {}, false);
  first.Open();
  std::vector<std::string> saved(count);
  for (size_t i = 0; i < count; ++i) {
    if (typed >> i & 1) {
      saved[i] = "saved" + std::to_string(i);
      first.User(i, saved[i]);
      if (layout.fields[i].is == Is::kNotKept) saved[i] = "";
    }
  }
  const Vector<String> state = first.Report();
  auto locked = [&](size_t i) { return layout.fields[i].is == Is::kReadonly || layout.fields[i].is == Is::kDisabled; };
  auto late = [&](size_t i) { return layout.fields[i].is == Is::kLateElement; };
  auto settle = [&](Model& model, size_t i) {
    if (model.settled[i]) return;
    model.settled[i] = true;
    if (!model.edited[i] && !saved[i].empty() && !locked(i)) model.values[i] = saved[i];
  };

  std::set<Model> seen;
  std::deque<std::pair<Model, std::vector<Step>>> todo;
  Model start;
  start.values.resize(count);
  start.edited.resize(count);
  start.settled.resize(count);
  todo.push_back({start, {}});
  seen.insert(start);
  while (!todo.empty()) {
    auto [model, steps] = todo.front();
    todo.pop_front();
    ++tally.states;

    auto play = [&, &steps = steps](TestPage& page, bool report_each_step) {
      for (const Step& step : steps) {
        switch (step.kind) {
          case 'p': page.ParseNext(); break;
          case 'd': page.Define(); break;
          case 'f': page.Finish(); break;
          case 'r': page.RunTasks(); break;
          case 'l': page.Load(); break;
          case 'o': page.TenSecondsLater(); break;
          case 'u': page.User(step.field, "user"); break;
          case 'c': page.User(step.field, ""); break;
          case 's': page.Script(step.field, "script"); break;
          case 'b': page.Blur(step.field); break;
        }
        if (report_each_step) page.RunReports();
      }
      page.RunReports();
    };
    TestPage page(layout, state);
    play(page, false);
    TestPage stepped(layout, state);
    play(stepped, true);
    std::vector<std::string> want(count);
    for (size_t i = 0; i < count; ++i) {
      if (layout.fields[i].is == Is::kNotKept) continue;
      const bool own = model.settled[i] || model.edited[i] || saved[i].empty();
      const bool gone = !own && late(i) && !model.defined && model.old;
      want[i] = own ? model.values[i] : gone ? "" : saved[i];
    }
    const std::vector<std::string> got = TestPage(layout, page.Report(), false).Open();
    const std::vector<std::string> kept = TestPage(layout, page.kept, false).Open();
    const std::vector<std::string> kept_each = TestPage(layout, stepped.kept, false).Open();
    for (const auto& [reopened, off] : {std::pair(&got, &tally.wrong), {&kept, &tally.late}, {&kept_each, &tally.late}}) {
      if (*reopened == want) continue;
      if (++*off > 3) continue;
      std::printf("%s %s typed=%u after '", off == &tally.wrong ? "wrong" : "late", layout.name, typed);
      for (const Step& step : steps) std::printf("%c%zu ", step.kind, step.field);
      std::printf("'");
      for (size_t i = 0; i < count; ++i) std::printf(" [%s|%s]", (*reopened)[i].c_str(), want[i].c_str());
      std::printf("\n");
    }

    auto go = [&](Model next, Step step) {
      if (!seen.insert(next).second) return;
      auto path = steps;
      path.push_back(step);
      todo.push_back({next, path});
    };
    if (model.parsed < count) {
      Model next = model;
      const bool form = layout.fields[next.parsed].in_form;
      do {
        ++next.parsed;
      } while (form && next.parsed < count && layout.fields[next.parsed].in_form);
      go(next, {'p'});
    } else if (!model.finished) {
      Model next = model;
      next.finished = true;
      go(next, {'f'});
    } else if (!model.loaded) {
      Model next = model;
      next.restored = true;
      for (size_t i = 0; i < count; ++i) {
        if (!late(i) || next.defined) settle(next, i);
      }
      if (!model.restored) go(next, {'r'});
      next.loaded = true;
      go(next, {'l'});
    }
    if (model.parsed == count && !model.old) {
      Model next = model;
      if (model.loaded) {
        next.old = true;
        go(next, {'o'});
      }
    }
    bool any_late = false;
    for (size_t i = 0; i < count; ++i) any_late |= late(i);
    if (any_late && !model.defined) {
      Model next = model;
      next.defined = true;
      next.defined_at = model.parsed + model.finished + model.restored + model.old;
      for (size_t i = 0; i < model.parsed; ++i) {
        if (late(i)) settle(next, i);
      }
      go(next, {'d'});
    }
    for (size_t i = 0; i < model.parsed; ++i) {
      if (late(i) && !model.defined) continue;
      for (const auto& [kind, value] : {std::pair<char, const char*>{'u', "user"}, {'c', ""}, {'s', "script"}}) {
        if (kind != 's' && locked(i)) continue;
        Model next = model;
        next.values[i] = value;
        if (kind != 's') next.edited[i] = true;
        go(next, {kind, i});
      }
      if (late(i) && model.edited[i] && (model.settled[i] || model.restored)) {
        Model next = model;
        next.edited[i] = false;
        next.settled[i] = true;
        go(next, {'b', i});
      }
    }
  }
}

}

}

Vector<String> first_state(const blink::Layout& layout) {
  blink::TestPage page(layout, {}, false);
  page.Open();
  for (size_t i = 0; i < layout.fields.size(); ++i) page.User(i, "text");
  return page.Report();
}

int main() {
  using namespace blink;
  const std::vector<Layout> layouts = {
      {"one", {{"a"}}},
      {"same-names", {{""}, {""}, {""}}},
      {"form-and-field", {{"q"}, {"who", true}, {"pick", true}}},
      {"locked-and-off", {{"a", false, Is::kReadonly}, {"b", false, Is::kDisabled}, {"c", false, Is::kNotKept}}},
      {"late-elements", {{"w", false, Is::kLateElement}, {"w", false, Is::kLateElement}, {"w"}}},
  };
  for (const Layout& layout : layouts) {
    Tally tally;
    for (unsigned typed = 0; typed < 1u << layout.fields.size(); ++typed) Walk(layout, typed, tally);
    std::printf("%s states=%d wrong=%d late=%d\n", layout.name, tally.states, tally.wrong, tally.late);
  }

  auto holds = [](const Vector<String>& state) {
    int found = 0;
    for (const String& part : state) found += part == String("old text");
    return found;
  };
  const Layout before = {"before", {{"a"}, {"gone"}}};
  TestPage full(before, {});
  full.Open();
  full.User(1, "old text");
  TestPage shorter(layouts[0], full.Report());
  std::printf("removed-field %d", holds(shorter.kept));
  shorter.Open();
  shorter.RunReports();
  std::printf(" %d", holds(shorter.kept));
  shorter.TenSecondsLater();
  shorter.RunReports();
  std::printf(" %d\n", holds(shorter.kept));

  TestPage typed_one(layouts[0], {});
  typed_one.Open();
  typed_one.User(0, "x");
  TestPage waits(layouts[0], full.Report());
  waits.ParseNext();
  waits.Finish();
  waits.RunTasks();
  waits.TenSecondsLater();
  waits.SetVisible(true);
  waits.TenSecondsLater();
  waits.RunReports();
  std::printf("still-loading %d\n", holds(waits.kept));
  waits.SetVisible(false);
  waits.Load();
  waits.TenSecondsLater();
  waits.Script(0, "changed");
  waits.RunReports();
  std::printf("hidden %d", holds(waits.kept));
  waits.SetVisible(true);
  waits.Changed();
  waits.RunReports();
  std::printf(" shown %d", holds(waits.kept));
  waits.TenSecondsLater();
  waits.RunReports();
  std::printf(" later %d watched %zu\n", holds(waits.kept), waits.document.page.observers.size());

  TestPage frozen(layouts[0], full.Report());
  frozen.Open();
  const auto overdue = std::move(frozen.document.reports.late);
  frozen.document.reports.late.clear();
  frozen.SetVisible(true);
  for (const auto& task : overdue) task();
  frozen.RunReports();
  std::printf("thawed %d", holds(frozen.kept));
  frozen.TenSecondsLater();
  frozen.RunReports();
  std::printf(" later %d\n", holds(frozen.kept));

  const Layout two = {"two", {{""}, {""}}};
  const Layout single = {"single", {{""}}};
  TestPage pair(two, {});
  pair.Open();
  pair.User(0, "search");
  pair.User(1, "comment");
  TestPage replaced(single, pair.Report());
  replaced.Open();
  replaced.Remove(0);
  replaced.Insert(0, "", "search");
  replaced.RunReports();
  TestPage front(single, pair.Report());
  front.Open();
  front.Insert(0, "", "");
  front.RunReports();
  std::printf("replaced [%s] front [%s]\n", TestPage(single, replaced.kept).Open()[0].c_str(),
              TestPage(single, front.kept).Open()[0].c_str());

  int waits_wrong = 0;
  int waits_checked = 0;
  for (int sequence = 0; sequence < 5 * 5 * 5 * 5 * 5 * 5 * 5; ++sequence) {
    TestPage page(layouts[0], full.Report());
    page.ParseNext();
    page.Finish();
    page.RunTasks();
    std::vector<std::pair<int, std::function<void()>>> waiting;
    int now = 0;
    int counted_from = -1;
    bool loaded = false;
    bool gave_up = false;
    for (int step = 0, rest = sequence; step < 7; ++step, rest /= 5) {
      const int action = rest % 5;
      if (action == 0 && !loaded) {
        loaded = true;
        page.Load();
        if (page.document.visible) counted_from = now;
      } else if (action == 1 && page.document.visible) {
        page.SetVisible(false);
        counted_from = -1;
      } else if (action == 2 && !page.document.visible) {
        page.SetVisible(true);
        if (loaded) counted_from = now;
      } else if (action > 2) {
        now += 5;
      }
      auto& late = page.document.reports.late;
      for (auto& task : late) waiting.push_back({now + 10, std::move(task)});
      late.clear();
      const bool frozen = action == 4 && !page.document.visible;
      for (size_t i = 0; !frozen && i < waiting.size();) {
        if (waiting[i].first > now) {
          ++i;
          continue;
        }
        waiting[i].second();
        waiting.erase(waiting.begin() + i);
      }
      gave_up |= counted_from >= 0 && now - counted_from >= 10;
      ++waits_checked;
      waits_wrong += holds(page.Report()) != !gave_up;
    }
  }
  std::printf("waits checked=%d wrong=%d\n", waits_checked, waits_wrong);

  TestPage only_load(layouts[0], typed_one.Report());
  only_load.ParseNext();
  only_load.Finish();
  only_load.Load();
  std::printf("load-first watched %zu\n", only_load.document.page.observers.size());

  Vector<String> changing = typed_one.Report();
  std::printf("changing-names");
  for (int turn = 0; turn < 4; ++turn) {
    const std::string name = "n" + std::to_string(turn);
    const Layout layout = {"changing", {{name.c_str()}}};
    TestPage page(layout, changing);
    page.Open();
    page.RunReports();
    changing = page.kept;
    std::printf(" %zu", changing.size());
  }
  std::printf("\n");

  const Layout tags = {"tags", {{"w", false, Is::kLateElement}, {"", false, Is::kLateElement}}};
  TestPage both(tags, {});
  both.Open();
  both.User(0, "W");
  both.User(1, "N");
  TestPage renamed(tags, both.Report());
  renamed.ParseNext();
  renamed.ParseNext();
  renamed.defined = true;
  for (size_t i = 0; i < 2; ++i) {
    renamed.Add(i);
    renamed.fields[i]->name = AtomicString("");
    renamed.document.EnsureFormController().RestoreControlStateOnUpgrade(*renamed.fields[i]);
    renamed.fields[i]->name = AtomicString(tags.fields[i].name);
  }
  renamed.Finish();
  renamed.RunTasks();
  std::printf("renamed [%s]\n", renamed.Value(0).c_str());

  const Layout owned = {"owned", {{"plain"}, {"w", true, Is::kLateElement}}};
  TestPage inside(owned, {});
  inside.Open();
  inside.User(0, "p");
  inside.User(1, "W");
  TestPage moved(owned, inside.Report());
  moved.ParseNext();
  moved.ParseNext();
  moved.defined = true;
  moved.Add(1);
  moved.fields[1]->form = nullptr;
  moved.document.EnsureFormController().RestoreControlStateOnUpgrade(*moved.fields[1]);
  moved.fields[1]->form = moved.form;
  moved.Finish();
  moved.RunTasks();
  std::printf("moved [%s]\n", moved.Value(1).c_str());

  const Layout named = {"named", {{"plain"}, {"w", false, Is::kLateElement}}};
  TestPage typed(named, {});
  typed.Open();
  typed.User(0, "p");
  typed.User(1, "typed");
  Vector<String> state = typed.Report();
  std::printf("named-late");
  for (int turn = 0; turn < 3; ++turn) {
    TestPage page(named, state);
    page.ParseNext();
    page.ParseNext();
    page.defined = true;
    page.Add(1);
    page.fields[1]->name = AtomicString("");
    page.document.EnsureFormController().RestoreControlStateOnUpgrade(*page.fields[1]);
    page.fields[1]->name = AtomicString("w");
    page.Finish();
    page.RunTasks();
    page.Load();
    page.RunReports();
    state = page.kept;
    std::printf(" [%s] %zu", page.Value(1).c_str(), state.size());
  }
  std::printf("\n");

  const Layout error_page = {"error-page", {}};
  TestPage offline(error_page, full.Report());
  offline.document.loader.unreachable.empty = false;
  offline.Open();
  offline.TenSecondsLater();
  offline.Changed();
  offline.RunReports();
  std::printf("error-page %d %d\n", offline.reports, holds(offline.kept));

  TestPage closed(layouts[1], first_state(layouts[1]));
  closed.ParseNext();
  closed.Script(0, "");
  closed.document.active = false;
  closed.RunReports();
  std::printf("detached %d\n", closed.reports);

  TestPage many(layouts[1], first_state(layouts[1]));
  many.Open();
  std::printf("complete-page watched %zu\n", many.document.page.observers.size());
  many.RunReports();
  std::printf("reports %d", many.reports);
  for (int turn = 0; turn < 2; ++turn) {
    for (int change = 0; change < 100; ++change) many.Script(change % 3, std::to_string(change));
    many.RunReports();
    std::printf(" %d", many.reports);
  }
  TestPage fresh(layouts[1], {});
  fresh.Open();
  fresh.User(0, "typed");
  fresh.RunReports();
  std::printf(" fresh %d\n", fresh.reports);
  std::printf("nothing-kept %zu\n", TestPage(layouts[0], {}).Report().size());
  return 0;
}
