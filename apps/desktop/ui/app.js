// DocuGrid shell (Phase 0). Plain script, no bundler, no third-party code.
// Loaded from 'self' only, as the CSP requires; it never builds HTML from strings.
'use strict';

(function () {
  const root = document.documentElement;
  const themeToggle = document.getElementById('theme-toggle');

  themeToggle.addEventListener('click', () => {
    const dark = root.getAttribute('data-theme') === 'dark';
    root.setAttribute('data-theme', dark ? 'light' : 'dark');
    themeToggle.textContent = dark ? 'Dark Chrome' : 'Light Chrome';
  });

  const railButtons = document.querySelectorAll('.rail-btn[data-mode]');
  const views = document.querySelectorAll('.workspace-view[data-view]');
  railButtons.forEach((button) => {
    button.addEventListener('click', () => {
      const mode = button.dataset.mode;
      railButtons.forEach((b) => b.classList.toggle('active', b === button));
      views.forEach((v) => v.classList.toggle('active', v.dataset.view === mode));
    });
  });

  const status = document.getElementById('ipc-status');
  const version = document.getElementById('app-version');
  const tauri = window.__TAURI__;
  if (!tauri || !tauri.core) {
    status.textContent = 'Core not available (opened outside DocuGrid)';
    status.classList.add('error');
    return;
  }
  tauri.core
    .invoke('app_info')
    .then((info) => {
      status.textContent = 'Secure core connected';
      status.classList.add('ok');
      version.textContent = `${info.name} ${info.version} · ${info.buildPhase}`;
    })
    .catch(() => {
      status.textContent = 'Core connection failed';
      status.classList.add('error');
    });
})();
