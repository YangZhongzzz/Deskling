(() => {
  const hasWebView = Boolean(window.chrome && window.chrome.webview);

  const CORNER_LABELS = {
    top_left: "左上角",
    top_right: "右上角",
    bottom_left: "左下角",
    bottom_right: "右下角",
  };

  let state = null;
  let toastTimer = null;
  let draggingSlider = false;

  const $ = (id) => document.getElementById(id);

  // Local preview mock when opening index.html directly outside WebView2.
  const mockState = {
    pet: {
      id: "qingge",
      name: "晴歌",
      sprite: "qingge",
      scale: 2,
      corner: "bottom_right",
      pos: null,
      lines: ["我在呢", "♪", "怎么了？", "歇一歇吧"],
      anim_strength: 1.0,
      snap_to_corner: true,
      hide_on_fullscreen: true,
      idle_actions: true,
    },
    auto_start: false,
    avatar_data_url: "",
    config_path: "C:\\Users\\Demo\\AppData\\Roaming\\Deskling\\config.toml",
    app_version: "0.1.0",
  };

  function send(action) {
    if (hasWebView) {
      window.chrome.webview.postMessage(action);
      return;
    }
    handleMockAction(action);
  }

  function handleMockAction(action) {
    const p = mockState.pet;
    switch (action.type) {
      case "ready":
        applyState(structuredClone(mockState));
        break;
      case "rename":
        if (action.name && action.name.trim()) p.name = action.name.trim().slice(0, 24);
        applyState(structuredClone(mockState));
        break;
      case "set_scale":
        p.scale = Math.min(4, Math.max(1, action.scale));
        applyState(structuredClone(mockState));
        break;
      case "preview_animation":
      case "set_animation":
        p.anim_strength = Math.round(Math.min(2, Math.max(0, action.value)) * 100) / 100;
        if (action.type === "set_animation") applyState(structuredClone(mockState));
        break;
      case "set_corner":
        p.corner = action.corner;
        p.pos = null;
        applyState(structuredClone(mockState));
        break;
      case "remember_position":
        p.pos = [1640, 760];
        applyState(structuredClone(mockState));
        break;
      case "set_snap":
        p.snap_to_corner = Boolean(action.enabled);
        applyState(structuredClone(mockState));
        break;
      case "set_hide_on_fullscreen":
        p.hide_on_fullscreen = Boolean(action.enabled);
        applyState(structuredClone(mockState));
        break;
      case "set_idle_actions":
        p.idle_actions = Boolean(action.enabled);
        applyState(structuredClone(mockState));
        break;
      case "trigger_action":
        showToast("info", `${p.name} 正在表演动作：${action.action}`);
        break;
      case "add_line":
        if (action.text && action.text.trim()) p.lines.push(action.text.trim().slice(0, 511));
        applyState(structuredClone(mockState));
        break;
      case "remove_line":
        if (action.index >= 0 && action.index < p.lines.length) p.lines.splice(action.index, 1);
        applyState(structuredClone(mockState));
        break;
      case "reset_lines":
        p.lines = ["我在呢", "♪", "怎么了？", "歇一歇吧"];
        applyState(structuredClone(mockState));
        break;
      case "preview_line":
        showToast("info", `晴歌试说：「${action.text}」`);
        break;
      case "poke_pet":
        showToast("info", `${p.name} 开心跳了一下 ♪`);
        break;
      case "set_auto_start":
        mockState.auto_start = Boolean(action.enabled);
        applyState(structuredClone(mockState));
        break;
      case "open_config_dir":
        showToast("info", "已打开配置目录");
        break;
      case "quit_app":
        showToast("info", "已请求退出 Deskling");
        break;
    }
  }

  function showToast(level, message) {
    const el = $("toast");
    el.textContent = message;
    el.classList.remove("hidden", "error");
    if (level === "error") el.classList.add("error");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => el.classList.add("hidden"), 2600);
  }

  function updateSliderVisual(value) {
    const num = Number(value);
    const pct = Math.min(100, Math.max(0, (num / 2) * 100));
    const slider = $("animSlider");
    slider.style.setProperty("--pct", `${pct}%`);

    const chip = $("animValueChip");
    chip.textContent = `${num.toFixed(2)}×`;
    chip.classList.remove("warm", "muted");
    if (num <= 0.005) {
      chip.classList.add("muted");
    } else if (num > 1.05) {
      chip.classList.add("warm");
    }

    $("animResetBtn").disabled = Math.abs(num - 1.0) < 0.005;
  }

  function renderLines(lines) {
    const list = $("linesList");
    $("linesCountBadge").textContent = String(lines.length);
    $("linesHeaderCount").textContent = `${lines.length} 条`;

    list.innerHTML = "";
    if (!lines.length) {
      const empty = document.createElement("div");
      empty.className = "empty-lines";
      empty.innerHTML =
        '<div class="empty-star">✦</div><div>还没有自定义台词，点击桌宠时会使用默认问候语</div>';
      list.appendChild(empty);
      return;
    }

    lines.forEach((line, index) => {
      const item = document.createElement("div");
      item.className = "line-item";

      const bullet = document.createElement("span");
      bullet.className = "line-bullet";
      bullet.textContent = "✦";

      const text = document.createElement("span");
      text.className = "line-text";
      text.textContent = line;

      const actions = document.createElement("div");
      actions.className = "line-actions";

      const previewBtn = document.createElement("button");
      previewBtn.type = "button";
      previewBtn.className = "line-preview-btn";
      previewBtn.title = "让桌宠立刻说这一句";
      previewBtn.innerHTML =
        '<svg viewBox="0 0 24 24" fill="currentColor"><polygon points="6 4 20 12 6 20 6 4"/></svg><span>试说</span>';
      previewBtn.addEventListener("click", () => {
        send({ type: "preview_line", text: line });
      });

      const delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "line-delete-btn";
      delBtn.title = "删除这条台词";
      delBtn.setAttribute("aria-label", "删除台词");
      delBtn.innerHTML =
        '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="3 6 5 6 21 6"/><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/><path d="M10 11v6"/><path d="M14 11v6"/><path d="M9 6V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2"/></svg>';
      delBtn.addEventListener("click", () => {
        send({ type: "remove_line", index });
      });

      actions.append(previewBtn, delBtn);
      item.append(bullet, text, actions);
      list.appendChild(item);
    });
  }

  function applyState(snapshot) {
    state = snapshot;
    const pet = snapshot.pet;

    if (snapshot.avatar_data_url) {
      $("petAvatar").src = snapshot.avatar_data_url;
    }

    $("petNameText").textContent = pet.name;

    const cornerLabel = CORNER_LABELS[pet.corner] || "右下角";
    const statusLoc = pet.pos ? "固定位置" : cornerLabel;
    $("petStatusPill").textContent = `${pet.scale}× · ${statusLoc}`;

    document.querySelectorAll("#scaleGroup .seg-btn").forEach((btn) => {
      btn.classList.toggle("active", Number(btn.dataset.scale) === pet.scale);
    });

    if (!draggingSlider) {
      $("animSlider").value = String(pet.anim_strength);
      updateSliderVisual(pet.anim_strength);
    }

    document.querySelectorAll(".corner-dot").forEach((btn) => {
      btn.classList.toggle("active", !pet.pos && btn.dataset.corner === pet.corner);
    });

    const miniStatus = $("miniScreenStatus");
    if (pet.pos) {
      miniStatus.textContent = "✦ 固定坐标";
      miniStatus.classList.add("fixed");
      $("positionSummary").textContent = `当前固定于坐标 (${pet.pos[0]}, ${pet.pos[1]})`;
      $("rememberPosText").textContent = "更新记住的位置";
    } else {
      miniStatus.textContent = `停靠 · ${cornerLabel}`;
      miniStatus.classList.remove("fixed");
      $("positionSummary").textContent = `当前停靠在屏幕${cornerLabel}`;
      $("rememberPosText").textContent = "记住当前位置";
    }

    $("snapToggle").checked = Boolean(pet.snap_to_corner);
    $("fullscreenToggle").checked = Boolean(pet.hide_on_fullscreen);
    $("idleActionsToggle").checked = pet.idle_actions !== false;
    $("autoStartToggle").checked = Boolean(snapshot.auto_start);

    renderLines(pet.lines || []);

    $("configPathText").textContent = snapshot.config_path || "";
    $("configPathText").title = snapshot.config_path || "";
    $("versionPill").textContent = `v${snapshot.app_version || "0.1.0"}`;
  }

  // Navigation switching
  document.querySelectorAll(".nav-item").forEach((btn) => {
    btn.addEventListener("click", () => {
      const target = btn.dataset.tab;
      document.querySelectorAll(".nav-item").forEach((b) => {
        b.classList.toggle("active", b === btn);
      });
      document.querySelectorAll(".tab-panel").forEach((panel) => {
        panel.classList.toggle("active", panel.id === `tab-${target}`);
      });
    });
  });

  // Avatar poke
  $("avatarBtn").addEventListener("click", () => {
    const btn = $("avatarBtn");
    btn.classList.remove("poked");
    void btn.offsetWidth;
    btn.classList.add("poked");
    send({ type: "poke_pet" });
  });

  // Inline pet rename
  function startRename() {
    if (!state) return;
    $("petNameDisplay").classList.add("hidden");
    $("petNameForm").classList.remove("hidden");
    const input = $("petNameInput");
    input.value = state.pet.name;
    input.focus();
    input.select();
  }

  function finishRename(commit) {
    const form = $("petNameForm");
    if (form.classList.contains("hidden")) return;
    const nextName = $("petNameInput").value.trim();
    form.classList.add("hidden");
    $("petNameDisplay").classList.remove("hidden");
    if (commit && nextName && state && nextName !== state.pet.name) {
      send({ type: "rename", name: nextName });
    }
  }

  $("editNameBtn").addEventListener("click", startRename);
  $("petNameText").addEventListener("dblclick", startRename);
  $("petNameForm").addEventListener("submit", (e) => {
    e.preventDefault();
    finishRename(true);
  });
  $("petNameInput").addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      finishRename(false);
    }
  });
  $("petNameInput").addEventListener("blur", () => {
    setTimeout(() => finishRename(true), 80);
  });

  // Scale selector
  document.querySelectorAll("#scaleGroup .seg-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      send({ type: "set_scale", scale: Number(btn.dataset.scale) });
    });
  });

  // Animation slider (live preview on input, persist on change)
  const animSlider = $("animSlider");
  animSlider.addEventListener("pointerdown", () => {
    draggingSlider = true;
  });
  const endSliderDrag = () => {
    draggingSlider = false;
  };
  window.addEventListener("pointerup", endSliderDrag);
  animSlider.addEventListener("input", () => {
    const val = Number(animSlider.value);
    updateSliderVisual(val);
    send({ type: "preview_animation", value: val });
  });
  animSlider.addEventListener("change", () => {
    draggingSlider = false;
    const val = Number(animSlider.value);
    updateSliderVisual(val);
    send({ type: "set_animation", value: val });
  });
  $("animResetBtn").addEventListener("click", () => {
    animSlider.value = "1";
    updateSliderVisual(1);
    send({ type: "set_animation", value: 1.0 });
  });

  // Corners & Remember Position
  document.querySelectorAll(".corner-dot").forEach((btn) => {
    btn.addEventListener("click", () => {
      send({ type: "set_corner", corner: btn.dataset.corner });
    });
  });
  $("rememberPosBtn").addEventListener("click", () => {
    send({ type: "remember_position" });
  });

  // Toggles
  $("snapToggle").addEventListener("change", (e) => {
    send({ type: "set_snap", enabled: e.target.checked });
  });
  $("fullscreenToggle").addEventListener("change", (e) => {
    send({ type: "set_hide_on_fullscreen", enabled: e.target.checked });
  });
  $("idleActionsToggle").addEventListener("change", (e) => {
    send({ type: "set_idle_actions", enabled: e.target.checked });
  });
  $("autoStartToggle").addEventListener("change", (e) => {
    send({ type: "set_auto_start", enabled: e.target.checked });
  });

  // Interactive actions showcase buttons
  document.querySelectorAll("#actionGrid .action-pill").forEach((btn) => {
    btn.addEventListener("click", () => {
      btn.classList.remove("triggered");
      void btn.offsetWidth;
      btn.classList.add("triggered");
      send({ type: "trigger_action", action: btn.dataset.action });
    });
  });

  // Lines management
  const newLineInput = $("newLineInput");
  const addLineBtn = $("addLineBtn");
  const syncAddBtn = () => {
    addLineBtn.disabled = newLineInput.value.trim().length === 0;
  };
  newLineInput.addEventListener("input", syncAddBtn);
  syncAddBtn();

  $("addLineForm").addEventListener("submit", (e) => {
    e.preventDefault();
    const text = newLineInput.value.trim();
    if (!text) return;
    send({ type: "add_line", text });
    newLineInput.value = "";
    syncAddBtn();
    newLineInput.focus();
  });

  $("resetLinesBtn").addEventListener("click", () => {
    send({ type: "reset_lines" });
  });

  // Config dir
  $("openConfigDirBtn").addEventListener("click", () => {
    send({ type: "open_config_dir" });
  });

  // Quit confirmation modal
  $("quitBtn").addEventListener("click", () => {
    $("quitModal").classList.remove("hidden");
  });
  $("cancelQuitBtn").addEventListener("click", () => {
    $("quitModal").classList.add("hidden");
  });
  $("quitModal").addEventListener("click", (e) => {
    if (e.target === $("quitModal")) {
      $("quitModal").classList.add("hidden");
    }
  });
  $("confirmQuitBtn").addEventListener("click", () => {
    $("quitModal").classList.add("hidden");
    send({ type: "quit_app" });
  });

  // Disable browser reload/print shortcuts so the window feels native.
  window.addEventListener("keydown", (e) => {
    if (
      e.key === "F5" ||
      ((e.ctrlKey || e.metaKey) && ["r", "R", "p", "P"].includes(e.key))
    ) {
      e.preventDefault();
    }
    if (e.key === "Escape" && !$("quitModal").classList.contains("hidden")) {
      $("quitModal").classList.add("hidden");
    }
  });

  // Receive host messages from Rust
  if (hasWebView) {
    window.chrome.webview.addEventListener("message", (event) => {
      const msg = event.data;
      if (!msg || typeof msg !== "object") return;
      if (msg.type === "state" && msg.snapshot) {
        applyState(msg.snapshot);
      } else if (msg.type === "toast") {
        showToast(msg.level || "info", msg.message || "");
      }
    });
  }

  send({ type: "ready" });
})();
