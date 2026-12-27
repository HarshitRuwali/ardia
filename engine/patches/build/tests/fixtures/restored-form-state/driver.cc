#include <cstdio>
#include <deque>
#include <map>
#include <set>
#include <string>
#include <vector>

#include "third_party/blink/renderer/core/html/forms/form_controller.h"

namespace blink {

FormController& Document::EnsureFormController() {
  if (!form_controller) form_controller = MakeGarbageCollected<FormController>(*this);
  return *form_controller;
}

namespace {

struct FieldSpec {
  const char* name;
  bool in_form = false;
  bool readonly = false;
  bool kept = true;
  bool custom = false;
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

struct Page {
  Page(const Layout& layout, const Vector<String>& state) : layout(layout) {
    if (state.size()) document.EnsureFormController().SetStateForNewControls(state);
    fields.resize(layout.fields.size());
    kept = Report();
    document.frame.client.report = [this] {
      kept = Report();
      ++reports;
    };
  }
  bool ParseNext() {
    if (parsed == fields.size()) return false;
    const bool form = layout.fields[parsed].in_form;
    do {
      Add(parsed++);
    } while (form && parsed < fields.size() && layout.fields[parsed].in_form);
    return true;
  }
  void Add(size_t i) {
    const FieldSpec& spec = layout.fields[i];
    ListedElement* control;
    HTMLElement* element;
    if (spec.custom) {
      auto* field = new CustomField;
      control = field, element = field;
    } else {
      auto* field = new Input;
      control = field, element = field;
    }
    control->name = AtomicString(spec.name);
    control->kept = spec.kept;
    element->readonly = spec.readonly;
    element->document = &document;
    if (spec.in_form) {
      if (!form) {
        form = new HTMLFormElement;
        form->document = &document;
        document.elements.push_back(form);
      }
      control->form = form;
      form->controls.push_back(control);
    }
    document.elements.push_back(element);
    document.EnsureFormController().InvalidateStatefulFormControlList();
    document.EnsureFormController().RestoreControlStateFor(*control);
    fields[i] = control;
  }
  void Finish() {
    document.finished = true;
    if (document.form_controller && document.form_controller->HasControlStates()) {
      document.form_controller->ScheduleRestore();
    }
  }
  static void Run(TaskRunner& runner) {
    auto tasks = std::move(runner.tasks);
    runner.tasks.clear();
    for (auto& task : tasks) task();
  }
  void RunTasks() { Run(document.runner); }
  void RunReports() { Run(document.reports); }
  void Changed(size_t i) {
#if defined(PATCHED)
    document.EnsureFormController().ControlChanged(*fields[i]);
#endif
  }
  void Script(size_t i, const std::string& value) {
    Value(i) = value;
    Changed(i);
  }
  void Load() { document.EnsureFormController().RestoreImmediately(); }
  std::string& Value(size_t i) {
    auto* input = dynamic_cast<Input*>(fields[i]);
    return input ? input->value : dynamic_cast<CustomField*>(fields[i])->value;
  }
  void User(size_t i, const std::string& value) {
    Value(i) = value;
    if (auto* input = dynamic_cast<Input*>(fields[i])) {
      input->edited = true;
    } else {
      fields[i]->ToHTMLElement().focused = true;
    }
    Changed(i);
  }
  Vector<String> Report() { return document.EnsureFormController().ControlStates()->ToStateVector(); }
  std::vector<std::string> Open() {
    while (ParseNext()) {}
    Finish();
    RunTasks();
    Load();
    std::vector<std::string> values;
    for (size_t i = 0; i < fields.size(); ++i) values.push_back(Value(i));
    return values;
  }

  const Layout& layout;
  Document document;
  HTMLFormElement* form = nullptr;
  std::vector<ListedElement*> fields;
  size_t parsed = 0;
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
  std::vector<std::string> values;
  std::vector<bool> edited;
  bool operator<(const Model& other) const {
    return std::tie(parsed, finished, restored, values, edited) <
           std::tie(other.parsed, other.finished, other.restored, other.values, other.edited);
  }
};

struct Tally {
  int states = 0;
  int wrong = 0;
  int prompt = 0;
  int late = 0;
};

void Walk(const Layout& layout, unsigned typed, Tally& tally) {
  const size_t count = layout.fields.size();
  Page first(layout, {});
  first.Open();
  std::vector<std::string> saved(count);
  for (size_t i = 0; i < count; ++i) {
    if (typed >> i & 1) {
      saved[i] = "saved" + std::to_string(i);
      first.User(i, saved[i]);
    }
  }
  const Vector<String> state = first.Report();
  auto restores = [&](size_t i) {
    return !saved[i].empty() && layout.fields[i].kept && !layout.fields[i].readonly;
  };

  std::set<Model> seen;
  std::deque<std::pair<Model, std::vector<Step>>> todo;
  Model start;
  start.values.resize(count);
  start.edited.resize(count);
  todo.push_back({start, {}});
  seen.insert(start);
  while (!todo.empty()) {
    auto [model, steps] = todo.front();
    todo.pop_front();
    ++tally.states;

    Page page(layout, state);
    for (const Step& step : steps) {
      switch (step.kind) {
        case 'p': page.ParseNext(); break;
        case 'f': page.Finish(); break;
        case 'r': page.RunTasks(); break;
        case 'l': page.Load(); break;
        case 'u': page.User(step.field, "user"); break;
        case 'c': page.User(step.field, ""); break;
        case 's': page.Script(step.field, "script"); break;
      }
    }
    page.RunReports();
    std::vector<std::string> want(count);
    for (size_t i = 0; i < count; ++i) {
      const bool waiting = !model.restored && !model.edited[i] && restores(i);
      if (layout.fields[i].kept && !(layout.fields[i].readonly && i < model.parsed && !model.edited[i])) {
        want[i] = waiting ? saved[i] : model.values[i];
      }
      if (layout.fields[i].readonly) want[i] = "";
    }
    Page again(layout, page.Report());
    const std::vector<std::string> got = again.Open();
    Page closed(layout, page.kept);
    const std::vector<std::string> kept = closed.Open();
    for (size_t i = 0; i < count; ++i) {
      int changes = 0;
      bool restored = false;
      bool plain = restores(i);
      for (const Step& step : steps) {
        if (step.kind == 'r' || step.kind == 'l') restored = true;
        if (step.field != i || (step.kind != 'u' && step.kind != 'c' && step.kind != 's')) continue;
        ++changes;
        if (step.kind == 's' && !restored) plain = false;
      }
      if (!plain || changes > 1) continue;
      ++tally.prompt;
      tally.late += kept[i] != want[i];
    }
    if (got != want) {
      ++tally.wrong;
      if (tally.wrong <= 3) {
        std::printf("wrong %s typed=%u after '", layout.name, typed);
        for (const Step& step : steps) std::printf("%c%zu ", step.kind, step.field);
        std::printf("'");
        for (size_t i = 0; i < count; ++i) std::printf(" [%s|%s]", got[i].c_str(), want[i].c_str());
        std::printf("\n");
      }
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
    } else if (!model.restored) {
      Model next = model;
      next.restored = true;
      for (size_t i = 0; i < count; ++i) {
        if (!next.edited[i] && restores(i)) next.values[i] = saved[i];
      }
      go(next, {'r'});
      go(next, {'l'});
    }
    for (size_t i = 0; i < model.parsed; ++i) {
      for (const auto& [kind, value] : {std::pair<char, const char*>{'u', "user"}, {'c', ""}, {'s', "script"}}) {
        Model next = model;
        next.values[i] = value;
        if (kind != 's') next.edited[i] = true;
        go(next, {kind, i});
      }
    }
  }
}

}

}

int main() {
  using namespace blink;
  const std::vector<Layout> layouts = {
      {"one", {{"a"}}},
      {"same-names", {{""}, {""}, {""}}},
      {"form-and-field", {{"q"}, {"who", true}, {"pick", true}}},
      {"readonly-and-off", {{"a"}, {"b", false, true}, {"c", false, false, false}}},
      {"custom", {{"a"}, {"w", false, false, true, true}}},
  };
  for (const Layout& layout : layouts) {
    Tally tally;
    for (unsigned typed = 0; typed < 1u << layout.fields.size(); ++typed) Walk(layout, typed, tally);
    std::printf("%s states=%d wrong=%d prompt=%d late=%d\n", layout.name, tally.states, tally.wrong, tally.prompt,
                tally.late);
  }
  const Layout before = {"before", {{"a"}, {"gone"}}};
  Page full(before, {});
  full.Open();
  full.User(1, "old text");
  auto holds = [](const Vector<String>& state) {
    int found = 0;
    for (const String& part : state) found += part == String("old text");
    return found;
  };
  Page shorter(layouts[0], full.Report());
  std::printf("removed-field %d", holds(shorter.Report()));
  shorter.Open();
  std::printf(" %d %d", holds(shorter.Report()), holds(shorter.kept));
  shorter.RunReports();
  std::printf(" %d\n", holds(shorter.kept));
  Page typed(layouts[1], {});
  typed.Open();
  for (size_t i = 0; i < 3; ++i) typed.User(i, "text");
  Page many(layouts[1], typed.Report());
  many.Open();
  std::printf("reports %d", many.reports);
  for (size_t i = 0; i < 3; ++i) many.Script(i, "");
  many.RunReports();
  std::printf(" %d", many.reports);
  for (size_t i = 0; i < 3; ++i) many.Script(i, "again");
  many.RunReports();
  std::printf(" %d\n", many.reports);
  Page turns(layouts[1], typed.Report());
  turns.Open();
  for (size_t i = 0; i < 3; ++i) {
    turns.Script(i, "");
    turns.RunReports();
  }
  std::printf("reports-in-turn %d\n", turns.reports);
  Page empty(layouts[0], {});
  std::printf("nothing-kept %zu\n", empty.Report().size());
  return 0;
}
