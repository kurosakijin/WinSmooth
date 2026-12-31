const items = [
  ["explorer", "Explorer", "Files", "Open folders with Win + E. Browse tabs, preview files, transfer folders and connect to FTP or SFTP servers."],
  ["tray-quick", "Quick Settings", "Desktop", "Press Win + A for wireless controls, volume, brightness and the full system tray."],
  ["gaming-performance", "Performance", "Capture", "Compare average and peak CPU, GPU and memory usage during a benchmark. Available counters depend on your drivers."],
  ["notepad", "Notepad", "Apps", "Keep notes in separate tabs. Check line endings, zoom, character count and encoding at a glance."],
  ["gaming", "Game Bar", "Capture", "Press Win + G on the desktop, in a browser or in a game. Take a screenshot or record locally with your choice of encoder."],
  ["clean-redesign", "WinClean", "System", "Review reclaimable space, installed apps and startup entries before making changes."],
  ["start", "Start menu", "Desktop", "Keep favorite apps pinned and browse the folders from your Start menu. Type a name to find an installed app."],
  ["settings-bar", "Taskbar", "Desktop", "Unlock the floating bar to reposition it. Choose a Windows or Smooth Start icon, or bring a custom bitmap."],
  ["search", "Search & Run", "Files", "Find apps in Start. Use Alt + Space with the optional NTFS search component to find files or run a command."],
  ["photos-gallery", "Photo Viewer", "Apps", "Move through a folder using the filmstrip. Zoom in, rotate pictures or start a slideshow."],
  ["media-app", "Player", "Apps", "Browse a music or video library, filter albums by artist and seek through local media. Codec support varies by format."],
  ["tube-redesign", "WinTube", "Apps", "Search YouTube or open a video link. Browse playlists, subscriptions and history from a dedicated app."],
  ["calculator", "Calculator", "Apps", "Switch between standard, scientific and programmer modes. Convert units and keep calculation history in view."],
  ["task-manager", "Task Manager", "System", "Press Ctrl + Shift + Esc to inspect processes, view hardware usage, manage startup apps or run a task."],
  ["defaults", "Settings", "System", "Change display, sound, connectivity and accessibility preferences. Set the default apps for opening files."],
  ["shortcuts", "Keyboard shortcuts", "System", "Find a global or in-app command and assign a new key combination or restore its default."],
  ["widget-cpu", "CPU activity", "Desktop", "Check processor usage from the taskbar and identify the apps using the most CPU."],
  ["widget-network", "Network activity", "Desktop", "Compare recent upload and download speeds in the network graph."],
  ["wifi", "Wi-Fi", "Desktop", "Find nearby wireless networks and manage your current connection."],
  ["bluetooth", "Bluetooth", "Desktop", "Check paired devices and their connection status from Quick Settings."],
  ["sound", "Sound", "Desktop", "Select an output device and adjust volume without leaving the taskbar."],
  ["player", "Now playing", "Desktop", "View cover art, pause playback and skip tracks in a compatible media session."],
  ["notes", "Notifications", "Desktop", "Read alerts and dismiss them individually or clear the entire list."],
  ["month", "Calendar", "Desktop", "Click the taskbar clock to browse dates separately from your notifications."],
  ["clips", "Clipboard", "Desktop", "Revisit recent copies and pin items you want to keep handy."],
  ["switcher", "Window switcher", "Desktop", "Use Alt + Tab to move between open apps and games."],
  ["task-view", "Task View", "Desktop", "Use Win + Tab to see your windows and virtual desktops together."],
  ["shot", "Screen snip", "Capture", "Press Win + Shift + S to select a region of your screen and copy the image to your clipboard."],
  ["rx-results", "Folder search", "Files", "Use the search field on the right to find a file in a folder, on a drive or across all drives."],
  ["view", "Folder Options", "Files", "Choose when Explorer shows thumbnails, hidden files, selection boxes and file extensions."],
  ["rx-menu", "File actions", "Files", "Copy a path, compress files or access installed extensions from a folder’s context menu."],
  ["disk", "Disk usage", "Files", "Scan an NTFS drive and see which folders take up the most space. Reading the volume requires administrator access."],
  ["disk-management", "Disk Management", "System", "Compare capacity and free space, then inspect the partition map. This preview uses sample volumes."],
  ["devices", "Device Manager", "System", "Check hardware status by category and open the details for an individual device."],
  ["device-details", "Device details", "System", "Inspect a driver, copy hardware information and access device actions."],
  ["events", "Event Viewer", "System", "Filter logs by level, source, event ID or text. Switch between the event message and its XML."],
  ["defender", "Defender", "System", "Open security and firewall controls from Settings. Microsoft Defender continues to provide protection."],
  ["reg", "Registry Editor", "System", "Navigate by path or key and compare value names, types and data side by side. The preview uses sample values."],
  ["recovery", "Recovery", "System", "If the desktop becomes unavailable, open files, view logs, start the taskbar or run setup to restore the shell."],
  ["setup", "WinSmooth setup", "System", "Review the components you want, add apps later or restore the Windows desktop using the same installer."]
].map(([id, name, category, description]) => ({ id, name, category, description }));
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

for (const name of ["Highlights","Desktop","Files","Apps","Capture","System","All"]) {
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
    tile.innerHTML = `<span class="image${panels.has(item.id) ? " panel" : ""}">
      <img src="screens/${item.id}.png" loading="lazy" alt=""></span>
      <span class="tile-info"><span class="tile-name">${item.name} <svg class="icon" aria-hidden="true"><use href="assets/ui.svg#expand"/></svg></span>
      <span class="tile-desc">${item.description}</span></span>`;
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
  $("#full").src = $("#original").href = "screens/" + item.id + ".png";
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
