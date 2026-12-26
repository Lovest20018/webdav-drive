import { createApp } from "vue";
import { initTheme } from "./composables/useTheme";
import { initI18n } from "./composables/useI18n";
import App from "./App.vue";
import "./style.css";

initTheme();
initI18n();
createApp(App).mount("#app");
