const $ = selector => document.querySelector(selector);
const menu = $(".menu");
const nav = $("#navigation");
function toggleMenu(open) {
  menu.setAttribute("aria-expanded", String(open));
  nav.classList.toggle("open", open);
}
menu.addEventListener("click", () => toggleMenu(!nav.classList.contains("open")));
document.addEventListener("click", event => {
  if (!menu.contains(event.target)) toggleMenu(false);
});
$("header").addEventListener("focusout", event => {
  if (!$("header").contains(event.relatedTarget)) toggleMenu(false);
});

const gallery = $("#gallery");
const search = $("#query");
const dialog = $("#preview");
const tabs = $("#categories");
const all = $("#show-all");
const highlights = 6;
const panels = new Set(["tray-quick","gaming-performance","gaming","widget-network","widget-cpu","player","sound","shot","month","notes","wifi","bluetooth","start","search","clips","settings-bar","switcher","task-view"]);
let category = "Highlights";
let visible;
let slides;
let slide;

for (const name of new Set(["Highlights","Desktop","Files","Apps","Capture","System",...items.map(item => item.category),"All"])) {
  const button = document.createElement("button");
  button.textContent = name;
  button.addEventListener("click", () => {
    search.value = "";
    category = name;
    render();
  });
  tabs.append(button);
}

function render() {
  const terms = search.value.trim().toLowerCase().split(/\s+/);
  visible = category === "Highlights" ? items.slice(0, highlights)
    : items.filter(item => {
      const text = [item.name, item.category, item.description].join(" ").toLowerCase();
      return (category === "All" || item.category === category) && terms.every(term => text.includes(term));
    });
  for (const tab of tabs.children) {
    tab.setAttribute("aria-pressed", String(category === tab.textContent));
  }
  gallery.replaceChildren(...visible.map(item => {
    const tile = document.createElement("button");
    tile.className = "tile";
    tile.dataset.open = item.id;
    tile.setAttribute("aria-label", "Preview " + item.name);
    tile.innerHTML = `<span class="image"><img loading="lazy" alt=""></span>
      <span class="tile-info"><span class="tile-name"><svg class="icon" aria-hidden="true"><use href="assets/ui.svg#expand"/></svg></span>
      <span class="tile-desc"></span></span>`;
    tile.querySelector(".image").classList.toggle("panel", panels.has(item.id));
    tile.querySelector("img").src = item.src;
    tile.querySelector(".tile-name").prepend(item.name);
    tile.querySelector(".tile-desc").textContent = item.description;
    return tile;
  }));
  $("#empty").hidden = visible.length > 0;
  $("#results").textContent = visible.length + (visible.length === 1 ? " result" : " results");
  all.hidden = category !== "Highlights";
}

function showSlide(index) {
  slide = (index + slides.length) % slides.length;
  const item = slides[slide];
  $("#preview-title").textContent = item.name;
  $("#full").src = $("#original").href = item.src;
  $("#full").alt = item.name + " in WinSmooth";
  $("#caption").textContent = item.description;
  $("#position").textContent = (slide + 1) + " / " + slides.length;
  for (const el of dialog.querySelectorAll("#previous,#position,#next")) el.hidden = slides.length < 2;
  dialog.scrollTop = 0;
}

document.addEventListener("click", event => {
  const trigger = event.target.closest("[data-open]");
  if (!trigger) return;
  slides = gallery.contains(trigger) ? visible : items;
  showSlide(slides.findIndex(item => item.id === trigger.dataset.open));
  dialog.showModal();
});
$("#close").onclick = () => dialog.close();
$("#previous").onclick = () => showSlide(slide - 1);
$("#next").onclick = () => showSlide(slide + 1);
dialog.onclick = event => {
  if (event.target !== dialog) return;
  const r = dialog.getBoundingClientRect();
  if (event.clientX < r.left || event.clientY < r.top || event.clientX > r.right || event.clientY > r.bottom) dialog.close();
};
function focusSearch() {
  toggleMenu(false);
  category = "All";
  search.value = "";
  render();
  search.focus({preventScroll:true});
  $("#apps").scrollIntoView();
}
$("#dock-search").onclick = $("#reset").onclick = focusSearch;
all.onclick = () => {
  category = "All";
  render();
  gallery.children[highlights].focus();
};
search.addEventListener("input", () => {
  category = search.value.trim() ? "All" : "Highlights";
  render();
});
document.addEventListener("keydown", event => {
  if (event.altKey || event.metaKey || event.ctrlKey) return;
  if (dialog.open) {
    if (event.key === "ArrowRight") showSlide(slide + 1);
    if (event.key === "ArrowLeft") showSlide(slide - 1);
  } else if (event.key === "Escape" && nav.classList.contains("open")) {
    toggleMenu(false);
    menu.focus();
  } else if (event.key === "/" && event.target !== search) {
    event.preventDefault();
    focusSearch();
  } else if (event.key === "Enter" && event.target === search) {
    event.preventDefault();
    gallery.firstElementChild?.click();
  }
});
render();
function clock() {
  const now = new Date();
  $("time").dateTime = now.toISOString();
  $("time").textContent = now.toLocaleTimeString("en-US", {hour:"numeric", minute:"2-digit"});
}
clock();
setInterval(clock, 10000);

async function releaseInfo() {
  try {
    const response = await fetch("https://api.github.com/repos/kurosakijin/WinSmooth/releases/latest", {
      credentials:"omit", referrerPolicy:"no-referrer", signal:AbortSignal.timeout(5000)
    });
    if (!response.ok) return;
    const data = await response.json();
    const exe = data.assets.find(asset => asset.name === "WinSmooth.exe" && asset.state === "uploaded");
    if (exe && /^v\d+\.\d+\.\d+$/.test(data.tag_name)) {
      $("[data-version]").textContent = data.tag_name;
      $("[data-size]").textContent = Math.round(exe.size / 1048576) + " MB";
    }
  } catch {
    // The release and installer links work even if GitHub rate-limits the metadata request.
  }
}
releaseInfo();
