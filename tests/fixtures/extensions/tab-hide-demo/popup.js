const list = document.getElementById("tabs");
const status = document.getElementById("status");

function say(text) {
  status.textContent = text;
}

function row(tab) {
  const item = document.createElement("li");
  item.className = tab.hidden ? "hidden" : "";
  const title = document.createElement("span");
  title.className = "title";
  title.textContent = tab.title || tab.url || `Tab ${tab.id}`;
  const badge = document.createElement("span");
  badge.className = "badge";
  badge.textContent = tab.pinned ? "pinned" : tab.hidden ? "hidden" : "";
  const toggle = document.createElement("button");
  toggle.textContent = tab.hidden ? "Show" : "Hide";
  toggle.addEventListener("click", async () => {
    if (tab.hidden) {
      await chrome.tabs.show(tab.id);
      say(`Shown: ${tab.title}`);
    } else {
      const hidden = await chrome.tabs.hide(tab.id);
      say(hidden.length ? `Hidden: ${tab.title}` : `${tab.title} can't be hidden (on screen, pinned or sharing)`);
    }
  });
  item.append(title, badge, toggle);
  return item;
}

async function render() {
  const tabs = await chrome.tabs.query({ windowType: "normal" });
  list.replaceChildren(...tabs.map(row));
  const hidden = tabs.filter((tab) => tab.hidden);
  if (!status.textContent) say(`${tabs.length} tabs, ${hidden.length} hidden`);
}

document.getElementById("hide-others").addEventListener("click", async () => {
  const others = await chrome.tabs.query({ windowType: "normal", hidden: false });
  const hidden = await chrome.tabs.hide(others.map((tab) => tab.id));
  say(`Hid ${hidden.length} of ${others.length} tabs; tabs on screen stay`);
});

document.getElementById("show-all").addEventListener("click", async () => {
  const hidden = await chrome.tabs.query({ windowType: "normal", hidden: true });
  await chrome.tabs.show(hidden.map((tab) => tab.id));
  say(`Showed ${hidden.length} tabs`);
});

chrome.tabs.onUpdated.addListener((tabId, changeInfo) => {
  if ("hidden" in changeInfo || "title" in changeInfo) render();
});
chrome.tabs.onCreated.addListener(render);
chrome.tabs.onRemoved.addListener(render);

render();
