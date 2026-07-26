const invoke = window.__TAURI__?.core?.invoke;

const form = document.getElementById('settings-form');
const message = document.getElementById('message');
const restartBanner = document.getElementById('restart-banner');
const restartButton = document.getElementById('restart-now');
const reloadButton = document.getElementById('reload');

const hotkeyInput = document.getElementById('hotkey');
const hotkeyCapture = document.getElementById('hotkey-capture');
const hotkeyValue = document.getElementById('hotkey-value');
const hotkeyInstruction = document.getElementById('hotkey-instruction');

const outputModeSelect = document.getElementById('output-mode');
const gpuPreferenceSelect = document.getElementById('gpu-preference');
const modelAutoSelectSelect = document.getElementById('model-auto-select');
const modelSelect = document.getElementById('model');
const languageSelect = document.getElementById('language');
const translationEnabledSelect = document.getElementById('translation-enabled');
const translationTargetLanguageSelect = document.getElementById('translation-target-language');
const loggingModeSelect = document.getElementById('logging-mode');

let isListening = false;

function formatKey(e) {
  const keys = [];
  if (e.ctrlKey) keys.push('Ctrl');
  if (e.metaKey) keys.push('Super');
  if (e.altKey) keys.push('Alt');
  if (e.shiftKey) keys.push('Shift');

  const key = e.key;
  if (!['Control', 'Shift', 'Alt', 'Meta', 'Super', 'ContextMenu'].includes(key)) {
    if (e.code === 'Space' || key === ' ') {
      keys.push('Space');
    } else if (key === 'Escape') {
      return '';
    } else if (key.length === 1) {
      keys.push(key.toUpperCase());
    } else if (key.startsWith('Arrow')) {
      keys.push(key.replace('Arrow', ''));
    } else if (key === 'Enter') {
      keys.push('Return');
    } else {
      keys.push(key);
    }
  } else {
    return '';
  }

  return keys.join('+');
}

function syncCaptureLabel() {
  hotkeyValue.textContent = hotkeyInput.value || 'Click to capture';
}

function syncModelControls() {
  const autoSelectEnabled = modelAutoSelectSelect.value === 'true';
  modelSelect.disabled = autoSelectEnabled;
  modelSelect.setAttribute('aria-disabled', autoSelectEnabled ? 'true' : 'false');
}

function syncTranslationControls() {
  const translationEnabled = translationEnabledSelect.value === 'true';
  translationTargetLanguageSelect.disabled = !translationEnabled;
  translationTargetLanguageSelect.setAttribute('aria-disabled', translationEnabled ? 'false' : 'true');
}

function handleHotkeyInput(e) {
  if (!isListening) return;
  e.preventDefault();
  e.stopPropagation();

  if (e.key === 'Escape' && !e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey) {
    stopListening();
    return;
  }

  const combo = formatKey(e);
  if (!combo) {
    return;
  }

  hotkeyValue.textContent = combo;

  hotkeyInput.value = combo;
  stopListening();
}

function startListening() {
  if (isListening) return;
  isListening = true;
  hotkeyCapture.classList.add('listening');
  hotkeyInstruction.textContent = 'Listening (Press Esc to cancel)';
  hotkeyValue.textContent = 'Press combo...';

  hotkeyCapture.focus();
  hotkeyCapture.addEventListener('keydown', handleHotkeyInput);
}

function stopListening() {
  isListening = false;
  hotkeyCapture.classList.remove('listening');
  hotkeyInstruction.textContent = 'Click to capture';
  hotkeyCapture.removeEventListener('keydown', handleHotkeyInput);

  syncCaptureLabel();
}

hotkeyCapture.addEventListener('click', startListening);
hotkeyCapture.addEventListener('focus', startListening);
hotkeyCapture.addEventListener('blur', stopListening);

function showMessage(kind, text) {
  message.className = `banner show ${kind}`;
  message.textContent = text;
}

function clearMessage() {
  message.className = 'banner';
  message.textContent = '';
}

function showRestartBanner() {
  restartBanner.classList.add('show');
}

function hideRestartBanner() {
  restartBanner.classList.remove('show');
}

function setFormValues(settings) {
  hotkeyInput.value = settings.hotkey_shortcut;
  syncCaptureLabel();
  outputModeSelect.value = settings.output_mode;
  gpuPreferenceSelect.value = settings.gpu_preference;
  modelAutoSelectSelect.value = String(settings.model_auto_select);
  modelSelect.value = settings.model;
  languageSelect.value = settings.language;
  translationEnabledSelect.value = String(settings.translation_enabled);
  translationTargetLanguageSelect.value = settings.translation_target_language;
  loggingModeSelect.value = settings.logging_mode;
  syncTranslationControls();
  syncModelControls();
}

async function loadSettings() {
  clearMessage();
  hideRestartBanner();

  if (!invoke) {
    showMessage('error', 'The Tauri command bridge is unavailable in this window.');
    return;
  }

  try {
    const settings = await invoke('load_settings');
    setFormValues(settings);
  } catch (error) {
    showMessage('error', String(error));
  }
}

async function saveSettings(event) {
  event.preventDefault();
  clearMessage();
  hideRestartBanner();

  if (!invoke) {
    showMessage('error', 'The Tauri command bridge is unavailable in this window.');
    return;
  }

  const payload = {
    hotkey_shortcut: hotkeyInput.value.trim(),
    output_mode: outputModeSelect.value,
    gpu_preference: gpuPreferenceSelect.value,
    model_auto_select: modelAutoSelectSelect.value === 'true',
    model: modelSelect.value,
    language: languageSelect.value,
    translation_enabled: translationEnabledSelect.value === 'true',
    translation_target_language: translationTargetLanguageSelect.value,
    logging_mode: loggingModeSelect.value
  };

  try {
    const result = await invoke('save_settings', { settings: payload });
    if (result.needs_restart) {
      // Restart banner replaces the success message: it carries the same
      // "saved" signal plus the actionable next step, avoiding double noise.
      showRestartBanner();
    } else {
      showMessage('success', `${result.message} Saved to ${result.config_path}.`);
    }
  } catch (error) {
    showMessage('error', String(error));
  }
}

async function restartApp() {
  if (!invoke) {
    showMessage('error', 'The Tauri command bridge is unavailable in this window.');
    return;
  }

  try {
    await invoke('restart_app');
  } catch (error) {
    showMessage('error', String(error));
  }
}

form.addEventListener('submit', saveSettings);
reloadButton.addEventListener('click', loadSettings);
restartButton.addEventListener('click', restartApp);
modelAutoSelectSelect.addEventListener('change', syncModelControls);
translationEnabledSelect.addEventListener('change', syncTranslationControls);
document.getElementById('close-window').addEventListener('click', async () => {
  if (!invoke) {
    return;
  }

  try {
    await invoke('hide_window');
  } catch {
    // Avoid falling back to browser close semantics, which can blank the webview.
  }
});
window.addEventListener('DOMContentLoaded', loadSettings);

// The window is hidden (not destroyed) on close, so JS state survives across
// show/hide cycles. Without this listener, a stale "Settings applied." or
// error banner persists from a previous session. The restart banner is
// intentionally NOT cleared here -- it represents a saved-but-not-applied
// change, which remains true until the user restarts.
const tauriWindow = window.__TAURI__?.window?.getCurrentWindow?.();
if (tauriWindow) {
  tauriWindow.onFocusChanged(({ payload: focused }) => {
    if (focused) {
      clearMessage();
    }
  });
}
