const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const ROWS = [
  [
    { label: "Esc", code: "Esc" }, { label: "1", code: "Num1" }, { label: "2", code: "Num2" },
    { label: "3", code: "Num3" }, { label: "4", code: "Num4" }, { label: "5", code: "Num5" },
    { label: "6", code: "Num6" }, { label: "7", code: "Num7" }, { label: "8", code: "Num8" },
    { label: "9", code: "Num9" }, { label: "0", code: "Num0" }, { label: "⌫", code: "Backspace", cls: "w20" }
  ],
  [
    { label: "Tab", code: "Tab", cls: "w15" }, { label: "Q", code: "Q" }, { label: "W", code: "W" },
    { label: "E", code: "E" }, { label: "R", code: "R" }, { label: "T", code: "T" },
    { label: "Y", code: "Y" }, { label: "U", code: "U" }, { label: "I", code: "I" },
    { label: "O", code: "O" }, { label: "P", code: "P" }, { label: "\\", code: "BackSlash" }
  ],
  [
    { label: "Caps", code: "Caps", cls: "w15" }, { label: "A", code: "A" }, { label: "S", code: "S" },
    { label: "D", code: "D" }, { label: "F", code: "F" }, { label: "G", code: "G" },
    { label: "H", code: "H" }, { label: "J", code: "J" }, { label: "K", code: "K" },
    { label: "L", code: "L" }, { label: "Enter", code: "Enter", cls: "w20" }
  ],
  [
    { label: "Shift", code: "Shift", cls: "w20" }, { label: "Z", code: "Z" }, { label: "X", code: "X" },
    { label: "C", code: "C" }, { label: "V", code: "V" }, { label: "B", code: "B" },
    { label: "N", code: "N" }, { label: "M", code: "M" }, { label: ",", code: "Comma" },
    { label: ".", code: "Dot" }, { label: "Shift", code: "Shift", cls: "w15" }
  ],
  [
    { label: "Ctrl", code: "Ctrl", cls: "w15" }, { label: "Alt", code: "Alt" },
    { label: "Cmd", code: "Cmd", cls: "w15" }, { label: "Space", code: "Space", cls: "w60" },
    { label: "Cmd", code: "Cmd", cls: "w15" }, { label: "Alt", code: "Alt" }
  ]
];

const kbEl = document.getElementById("keyboard");
const keyEls = new Map();

for (const row of ROWS) {
  const rowDiv = document.createElement("div");
  rowDiv.className = "kb-row";
  for (const k of row) {
    const btn = document.createElement("button");
    btn.className = `key ${k.cls || ""}`;
    btn.textContent = k.label;
    btn.addEventListener("mousedown", () => {
      btn.classList.add("pressed");
      const vel = 0.4 + Math.random() * 0.55;
      updateVelocityUI(k.label, vel, vel < 0.48 ? "soft" : vel < 0.78 ? "mid" : "hard");
      invoke("trigger_test_key", { key: k.code, velocity: vel });
    });
    btn.addEventListener("mouseup", () => btn.classList.remove("pressed"));
    btn.addEventListener("mouseleave", () => btn.classList.remove("pressed"));
    rowDiv.appendChild(btn);
    if (!keyEls.has(k.code)) keyEls.set(k.code, []);
    keyEls.get(k.code).push(btn);
  }
  kbEl.appendChild(rowDiv);
}

const velLabel = document.getElementById("vel-label");
const velLayer = document.getElementById("vel-layer");
const velBar = document.getElementById("vel-bar");
const statusBadge = document.getElementById("status-badge");
const enabledToggle = document.getElementById("enabled-toggle");
const volSlider = document.getElementById("vol-slider");
const volVal = document.getElementById("vol-val");
const sensSlider = document.getElementById("sens-slider");
const sensVal = document.getElementById("sens-val");
const keyupToggle = document.getElementById("keyup-toggle");
const packCards = document.querySelectorAll(".pack-card");

let currentSettings = {
  enabled: true,
  pack: "thock",
  volume: 0.85,
  sensitivity: 0.65,
  keyup_enabled: true
};

function updateVelocityUI(keyName, velocity, layer) {
  const pct = Math.round(velocity * 100);
  velLabel.textContent = `${keyName} • ${pct}%`;
  velLayer.textContent = layer.toUpperCase();
  velBar.style.width = `${pct}%`;
}

function syncUI(s) {
  currentSettings = s;
  enabledToggle.checked = s.enabled;
  statusBadge.textContent = s.enabled ? "Listening" : "Muted";
  statusBadge.classList.toggle("muted", !s.enabled);
  volSlider.value = Math.round(s.volume * 100);
  volVal.textContent = `${Math.round(s.volume * 100)}%`;
  sensSlider.value = Math.round(s.sensitivity * 100);
  sensVal.textContent = `${Math.round(s.sensitivity * 100)}%`;
  keyupToggle.checked = s.keyup_enabled;
  packCards.forEach((c) => c.classList.toggle("active", c.dataset.pack === s.pack));
}

async function pushSettings() {
  const updated = await invoke("update_settings", { newSettings: currentSettings });
  syncUI(updated);
}

enabledToggle.addEventListener("change", () => {
  currentSettings.enabled = enabledToggle.checked;
  pushSettings();
});

volSlider.addEventListener("input", () => {
  currentSettings.volume = Number(volSlider.value) / 100;
  volVal.textContent = `${volSlider.value}%`;
  pushSettings();
});

sensSlider.addEventListener("input", () => {
  currentSettings.sensitivity = Number(sensSlider.value) / 100;
  sensVal.textContent = `${sensSlider.value}%`;
  pushSettings();
});

keyupToggle.addEventListener("change", () => {
  currentSettings.keyup_enabled = keyupToggle.checked;
  pushSettings();
});

packCards.forEach((card) => {
  card.addEventListener("click", () => {
    currentSettings.pack = card.dataset.pack;
    pushSettings();
    invoke("trigger_test_key", { key: "Space", velocity: 0.82 });
  });
});

(async () => {
  const s = await invoke("get_settings");
  syncUI(s);

  await listen("settings-changed", (event) => syncUI(event.payload));

  await listen("key-event", (event) => {
    const { key, velocity, layer, pressed } = event.payload;
    const targets = keyEls.get(key) || [];
    targets.forEach((el) => el.classList.toggle("pressed", pressed));
    if (pressed) {
      updateVelocityUI(key, velocity, layer);
    }
  });
})();
