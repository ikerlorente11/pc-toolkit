<template>
  <div class="connect">
    <form class="card box" @submit.prevent="submit">
      <img src="/mark.svg" alt="" width="56" height="56" />
      <h1>{{ reconnect ? 'Vuelve a conectar tu cuenta' : 'Conecta tu Archivador' }}</h1>
      <p class="muted">
        {{ reconnect
          ? 'El Archivador ya no acepta la contraseña de este PC (caducó o se revocó). Escribe la de tu cuenta otra vez.'
          : 'Sube, baja y sincroniza carpetas de este PC con tu nube. Tu contraseña solo se usa ahora: este PC recibe una contraseña de aplicación propia, que se puede revocar desde la web.' }}
      </p>
      <label class="field">
        <span>Dirección</span>
        <input class="input" v-model="url" placeholder="https://elarchivador.pistation.dev" autocomplete="url" />
      </label>
      <label class="field">
        <span>Usuario</span>
        <input class="input" v-model="user" autocomplete="username" autofocus />
      </label>
      <label class="field">
        <span>Contraseña</span>
        <input class="input" v-model="password" type="password" autocomplete="current-password" />
      </label>
      <details :open="!!lan">
        <summary>Dirección en casa (opcional)</summary>
        <label class="field">
          <input class="input" v-model="lan" placeholder="http://192.168.1.202:8040" />
          <small>En casa las subidas y bajadas van por aquí, sin pasar por internet (unas dos veces más rápido). Fuera, se usa la de arriba sola.</small>
        </label>
      </details>
      <p v-if="error" class="error"><Icon name="warning" :size="16" /> {{ error }}</p>
      <button class="btn primary" :disabled="busy || !url || !user || !password">
        {{ busy ? 'Conectando…' : 'Conectar' }}
      </button>
    </form>
  </div>
</template>

<script setup lang="ts">
import { ref } from 'vue'
import Icon from '../components/Icon.vue'
import { api, errorText } from '../lib/api'
import { store } from '../lib/store'

const props = defineProps<{ reconnect?: boolean }>()
const reconnect = props.reconnect
const prev = store.account?.account
const url = ref(prev?.url || 'https://elarchivador.pistation.dev')
const user = ref(prev?.user || '')
const password = ref('')
const lan = ref(prev?.lan_url || '')
const busy = ref(false)
const error = ref('')

async function submit() {
  busy.value = true
  error.value = ''
  try {
    store.account = await api.connect(url.value, user.value, password.value, lan.value.trim() || null)
  } catch (e) {
    error.value = errorText(e)
  } finally {
    busy.value = false
    password.value = ''
  }
}
</script>

<style scoped>
.connect { height: 100%; display: grid; place-items: center; padding: 24px; overflow: auto; }
.box { width: min(440px, 100%); padding: 28px; display: grid; gap: 14px; }
.box img { margin-bottom: -4px; }
h1 { margin: 0; font-size: 22px; letter-spacing: -.01em; }
p { margin: 0; line-height: 1.5; }
details summary { cursor: pointer; color: var(--muted); font-weight: 600; font-size: 13px; margin-bottom: 8px; }
.error { color: var(--danger); display: flex; gap: 8px; align-items: flex-start; font-weight: 600; }
.btn.primary { justify-content: center; height: 40px; margin-top: 4px; }
</style>
