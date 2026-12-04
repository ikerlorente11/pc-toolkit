import { createApp } from 'vue'
import './desktop.css'
import './lib/theme'

// the karaoke's stage on the TV is this same page in a window of its own (#escenario): only the stage loads there
const raiz = location.hash === '#escenario' ? import('./EscenarioApp.vue') : import('./App.vue')
raiz.then((m) => createApp(m.default).mount('#app'))
