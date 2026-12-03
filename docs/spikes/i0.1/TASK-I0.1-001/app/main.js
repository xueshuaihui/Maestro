// Spike frontend: it only reports what the shell exposes, it does not drive behaviour.
// All lifecycle behaviour is implemented and observed on the Rust side (src-tauri/src).
const osLabel = document.querySelector("#os");
if (osLabel && navigator.userAgentData?.platform) {
  osLabel.textContent = navigator.userAgentData.platform;
}
