<template>
  <section class="settings">
    <h1>Ajustes</h1>

    <div class="card group">
      <h2>Cuenta</h2>
      <div class="account" v-if="store.account?.account">
        <img src="/mark.svg" alt="" width="40" height="40" />
        <div class="who">
          <strong>{{ store.account.account.name || store.account.account.user }}</strong>
          <span class="muted ellipsis">{{ store.account.account.user }} · {{ store.account.account.url }}</span>
          <span v-if="store.account.lan" class="pill ok tiny">Conectado por la red de casa</span>
        </div>
        <button class="btn danger" @click="disconnect">Desconectar</button>
      </div>
      <label class="field">
        <span>Dirección en casa</span>
        <div class="pick">
          <input class="input" v-model="lan" placeholder="http://192.168.1.202:8040" />
          <button class="btn" :disabled="lan === (store.account?.account?.lan_url || '')" @click="saveLan">Guardar</button>
        </div>
        <small>Si responde, las transferencias van por aquí sin salir de casa (unas dos veces más rápido); si no, por la dirección pública. Vacía para no usarla.</small>
      </label>
    </div>

    <div class="card group" v-if="s">
      <h2>Transferencias</h2>
      <label class="field">
        <span>A la vez</span>
        <select class="input narrow" v-model.number="s.parallel" @change="save">
          <option v-for="n in 8" :key="n" :value="n">{{ n }}</option>
        </select>
      </label>
      <div class="two">
        <label class="field">
          <span>Límite de subida</span>
          <select class="input" v-model.number="s.limit_up" @change="save">
            <option v-for="o in limits" :key="o.v" :value="o.v">{{ o.t }}</option>
          </select>
        </label>
        <label class="field">
          <span>Límite de bajada</span>
          <select class="input" v-model.number="s.limit_down" @change="save">
            <option v-for="o in limits" :key="o.v" :value="o.v">{{ o.t }}</option>
          </select>
        </label>
      </div>
      <label class="field">
        <span>Descargas</span>
        <div class="pick">
          <input class="input" :value="s.download_dir || defaultDownloads" readonly />
          <button class="btn" @click="pickDownloads">Cambiar…</button>
        </div>
        <small>Dónde va lo que descargas con «Descargar» (con «Descargar en…» se elige cada vez).</small>
      </label>
    </div>

    <div class="card group" v-if="s">
      <h2>Windows</h2>
      <p class="muted">En la bandeja (junto al reloj): <strong>un clic</strong> (con cualquier botón) en el icono de El Archivador abre el panel con cómo va todo, y en su menú «⋯» están pausar y salir; <strong>doble clic</strong>, esta ventana.</p>
      <p v-if="s.managed" class="muted">Se inicia con Windows desde PC Toolkit (la herramienta El Archivador), en la bandeja, sincronizando.</p>
      <label v-else class="toggle"><input type="checkbox" v-model="s.autostart" @change="api.autostart(s!.autostart)" /> <span>Iniciar con Windows <small class="muted">(en la bandeja, sincronizando)</small></span></label>
      <label class="toggle"><input type="checkbox" v-model="s.send_to" @change="api.sendTo(s!.send_to)" /> <span>«El Archivador» en el menú <em>Enviar a</em> del Explorador</span></label>
      <label class="toggle"><input type="checkbox" v-model="s.notify" @change="save" /> <span>Avisos de Windows <small class="muted">(conflictos, borrados por confirmar, carpetas detenidas)</small></span></label>
    </div>

    <div class="card group" v-if="s">
      <h2>Acerca de</h2>
      <p class="muted">El Archivador {{ s.version }} para Windows · {{ s.computer }}</p>
      <p class="muted">Se actualiza solo. Si lo tienes con PC Toolkit, también desde su gestor.</p>
    </div>
  </section>
</template>

<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { confirm, pickLocal } from '../lib/dialogs'
import { api, errorText, type Settings } from '../lib/api'
import { store, toast } from '../lib/store'

const s = ref<Settings | null>(null)
const lan = ref(store.account?.account?.lan_url || '')
const defaultDownloads = ref('')
const limits = [
  { v: 0, t: 'Sin límite' }, { v: 256, t: '256 KB/s' }, { v: 512, t: '512 KB/s' }, { v: 1024, t: '1 MB/s' },
  { v: 2048, t: '2 MB/s' }, { v: 5120, t: '5 MB/s' }, { v: 10240, t: '10 MB/s' }, { v: 20480, t: '20 MB/s' },
]

async function save() {
  if (!s.value) return
  await api.saveSettings({ parallel: s.value.parallel, limitUp: s.value.limit_up, limitDown: s.value.limit_down, notify: s.value.notify, downloadDir: s.value.download_dir })
}

async function pickDownloads() {
  const dir = await pickLocal({ mode: 'folder', title: 'Carpeta de descargas', subtitle: 'Donde se guarda lo que bajas de la nube.', ok: 'Usar esta carpeta', start: s.value?.download_dir || defaultDownloads.value })
  if (dir && s.value) {
    s.value.download_dir = dir[0]
    await save()
  }
}

async function saveLan() {
  try {
    store.account = await api.setLan(lan.value.trim() || null)
    toast(store.account.lan ? 'Conectado por la red de casa' : lan.value.trim() ? 'Guardada (ahora no responde: se usa la pública)' : 'Sin dirección en casa')
  } catch (e) {
    toast(errorText(e), true)
  }
}

async function disconnect() {
  const ok = await confirm({ title: '¿Desconectar este PC?', text: 'Deja de estar conectado a tu Archivador. Las carpetas sincronizadas esperan hasta que vuelvas a conectar; no se borra nada.', ok: 'Desconectar', danger: true })
  if (ok) store.account = await api.disconnect()
}

onMounted(async () => {
  s.value = await api.settings()
  defaultDownloads.value = await api.downloadsDir()
})
</script>

<style scoped>
.settings { height: 100%; overflow: auto; padding: 18px 22px 28px; display: grid; gap: 14px; align-content: start; max-width: 760px; }
h1 { margin: 0; font-size: 20px; }
.group { padding: 16px 18px; display: grid; gap: 14px; }
h2 { margin: 0; font-size: 14px; text-transform: uppercase; letter-spacing: .04em; color: var(--faint); }
.account { display: grid; grid-template-columns: 40px minmax(0, 1fr) auto; gap: 12px; align-items: center; }
.who { display: grid; gap: 2px; min-width: 0; }
.tiny { justify-self: start; margin-top: 3px; }
.pick { display: flex; gap: 8px; }
.narrow { width: 120px; }
.two { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; }
.toggle { display: flex; gap: 10px; align-items: center; cursor: pointer; }
.toggle input { width: 16px; height: 16px; accent-color: var(--accent); }
p { margin: 0; }
</style>
