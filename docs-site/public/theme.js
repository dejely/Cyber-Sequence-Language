{
  const key = "csl-theme";
  const root = document.documentElement;
  const system = window.matchMedia("(prefers-color-scheme: dark)");

  function normalize(value) {
    return value === "light" || value === "dark" ? value : "system";
  }

  let preference = "system";
  try {
    preference = normalize(localStorage.getItem(key));
  } catch {
    // Storage can be unavailable in restricted browsing contexts.
  }

  function applyTheme() {
    root.dataset.theme = preference === "system"
      ? (system.matches ? "dark" : "light")
      : preference;
  }

  applyTheme();
  system.addEventListener("change", applyTheme);

  document.addEventListener("DOMContentLoaded", () => {
    const picker = document.querySelector("[data-theme-select]");
    picker.value = preference;
    picker.parentElement.hidden = false;

    picker.addEventListener("change", () => {
      preference = normalize(picker.value);
      applyTheme();

      try {
        if (preference === "system") localStorage.removeItem(key);
        else localStorage.setItem(key, preference);
      } catch {
        // The selection still applies to the current page.
      }
    });

    window.addEventListener("storage", (event) => {
      if (event.key !== key && event.key !== null) return;
      preference = normalize(event.newValue);
      picker.value = preference;
      applyTheme();
    });
  }, { once: true });
}
