import { createApp } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import App from './App.vue'
import Panel from './Panel.vue'
import './style.css'

// the same page is the whole window and the tray's panel (src-tauri/src/panel.rs)
const panel = getCurrentWindow().label === 'panel'
if (panel) document.documentElement.classList.add('panel')
createApp(panel ? Panel : App).mount('#app')
