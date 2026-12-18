(() => {
  const root = document.documentElement;
  const titles = {
    zh: "桌面工具箱 · 剪贴板管理器与小组件看板",
    en: "Desktop Toolbox · Clipboard manager and widget board",
  };

  function applyLanguage(language, persist) {
    const next = language === "en" ? "en" : "zh";
    root.dataset.lang = next;
    root.lang = next === "en" ? "en" : "zh-CN";
    document.title = titles[next];
    if (persist) {
      try {
        localStorage.setItem("desktop-toolbox-language", next);
      } catch (_) {
        // Storage can be disabled; the switch still works for this page.
      }
    }
    document.querySelectorAll("[data-language-toggle]").forEach((button) => {
      button.setAttribute("aria-pressed", String(next === "en"));
      button.setAttribute("aria-label", next === "en" ? "切换到中文" : "Switch to English");
    });
  }

  document.querySelectorAll("[data-language-toggle]").forEach((button) => {
    button.addEventListener("click", () => {
      applyLanguage(root.dataset.lang === "en" ? "zh" : "en", true);
    });
  });

  // Pick up the language selected on a previous page of the site.
  try {
    const saved = localStorage.getItem("desktop-toolbox-language");
    if (saved === "en" || saved === "zh") {
      applyLanguage(saved, false);
    }
  } catch (_) {
    // Ignore storage restrictions.
  }

  const currentYear = new Date().getFullYear();
  document.querySelectorAll("[data-current-year]").forEach((el) => {
    el.textContent = String(currentYear);
  });
})();
