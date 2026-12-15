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
  <LocalPicker v-if="dialogs.pick" :key="dialogs.pick.title" v-bind="dialogs.pick" @close="dialogs.pick.done(null)" @pick="dialogs.pick.done($event)" />
</template>

<script setup lang="ts">
import { nextTick, ref, watch } from 'vue'
import LocalPicker from './LocalPicker.vue'
import { dialogs } from '../lib/dialogs'

const okButton = ref<HTMLButtonElement | null>(null)
// the answer is a key away: Enter says yes, Esc says no
watch(() => dialogs.confirm, async (c) => { if (c) { await nextTick(); okButton.value?.focus() } })
</script>

<style scoped>
.confirm { width: min(440px, 100%); }
.confirm header { padding-bottom: 10px; }
.danger-solid { background: var(--danger); border-color: var(--danger); color: #fff; }
.danger-solid:hover { filter: brightness(1.08); background: var(--danger) !important; }
</style>
