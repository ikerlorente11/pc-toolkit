<template>
  <div v-if="dialogs.confirm" class="overlay" @mousedown.self="dialogs.confirm.done(false)" @keydown.esc="dialogs.confirm.done(false)">
    <form class="card dialog confirm" @submit.prevent="dialogs.confirm.done(true)">
      <header>
        <h2>{{ dialogs.confirm.title }}</h2>
        <p>{{ dialogs.confirm.text }}</p>
      </header>
      <footer>
        <button type="button" class="btn" @click="dialogs.confirm.done(false)">{{ dialogs.confirm.cancel || 'Cancelar' }}</button>
        <button ref="okButton" class="btn" :class="dialogs.confirm.danger ? 'danger-solid' : 'primary'">{{ dialogs.confirm.ok }}</button>
      </footer>
    </form>
  </div>
  <div v-if="dialogs.icon" class="overlay" @mousedown.self="dialogs.icon.done(null)" @keydown.esc="dialogs.icon.done(null)">
    <div class="card dialog icons" tabindex="-1" ref="iconBox">
      <header>
        <h2>{{ dialogs.icon.title }}</h2>
        <p>Se ve igual en la web, en el móvil y en los demás ordenadores.</p>
      </header>
      <div class="body">
        <div class="grid">
          <button type="button" class="choice" :class="{ on: !currentIcon }" @click="dialogs.icon.done('')">
            <span class="badge plain"><Icon name="folder" :size="22" /></span>
            <span>Carpeta normal</span>
          </button>
          <button v-for="i in FOLDER_ICONS" :key="i.id" type="button" class="choice" :class="{ on: currentIcon === i.id }"
                  @click="dialogs.icon.done(i.id)">
            <span class="badge" :style="{ color: i.color, background: tint(i.color) }">
              <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"
                   stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" v-html="i.paths" />
            </span>
            <span>{{ i.label }}</span>
          </button>
        </div>
      </div>
      <footer><button type="button" class="btn" @click="dialogs.icon.done(null)">Cancelar</button></footer>
    </div>
  </div>
  <LocalPicker v-if="dialogs.pick" :key="dialogs.pick.title" v-bind="dialogs.pick" @close="dialogs.pick.done(null)" @pick="dialogs.pick.done($event)" />
</template>

<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import Icon from './Icon.vue'
import LocalPicker from './LocalPicker.vue'
import { dialogs } from '../lib/dialogs'
import { FOLDER_ICONS, folderIcon, tint } from '../lib/folderIcons'

const okButton = ref<HTMLButtonElement | null>(null)
// the answer is a key away: Enter says yes, Esc says no
watch(() => dialogs.confirm, async (c) => { if (c) { await nextTick(); okButton.value?.focus() } })

const iconBox = ref<HTMLDivElement | null>(null)
const currentIcon = computed(() => folderIcon(dialogs.icon?.current)?.id || '')
// Esc closes it: the focus goes inside
watch(() => dialogs.icon, async (c) => { if (c) { await nextTick(); iconBox.value?.focus() } })
</script>

<style scoped>
.confirm { width: min(440px, 100%); }
.confirm header { padding-bottom: 10px; }
.icons { width: min(620px, 100%); outline: none; }
.icons .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(132px, 1fr)); gap: 8px; }
.choice {
  display: flex; align-items: center; gap: 10px; padding: 8px 10px; border: 1px solid var(--line); border-radius: 10px;
  background: var(--surface); color: var(--text); font: inherit; font-size: 13px; text-align: left; cursor: pointer;
}
.choice:hover { background: var(--surface-2); }
.choice.on { border-color: var(--accent); box-shadow: 0 0 0 3px var(--accent-soft); font-weight: 600; }
.badge { width: 36px; height: 36px; border-radius: 10px; display: grid; place-items: center; flex: none; }
.badge.plain { background: color-mix(in srgb, var(--accent) 14%, transparent); color: var(--accent); }
.danger-solid { background: var(--danger); border-color: var(--danger); color: #fff; }
.danger-solid:hover { filter: brightness(1.08); background: var(--danger) !important; }
</style>
