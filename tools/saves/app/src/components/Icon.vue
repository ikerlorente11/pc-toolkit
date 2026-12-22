<template>
  <svg class="icon" :width="size" :height="size" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"
       stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" v-html="paths[name] || ''" />
</template>

<script setup lang="ts">
/** The few line icons the app uses (24×24, drawn with the text's colour). */
withDefaults(defineProps<{ name: string; size?: number }>(), { size: 18 })
const paths: Record<string, string> = {
  back: '<path d="m15 6-6 6 6 6"/>',
  branch: '<circle cx="7" cy="5" r="2.2"/><circle cx="7" cy="19" r="2.2"/><circle cx="17" cy="8" r="2.2"/><path d="M7 7.2v9.6"/><path d="M17 10.2c0 4-10 2-10 6.6"/>',
  check: '<path d="m5 12 5 5 9-10"/>',
  clock: '<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 2"/>',
  dots: '<circle cx="5" cy="12" r="1.3"/><circle cx="12" cy="12" r="1.3"/><circle cx="19" cy="12" r="1.3"/>',
  lock: '<rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>',
  pad: '<path d="M7.5 7h9a5 5 0 0 1 4.9 4l.6 4a2.6 2.6 0 0 1-4.6 2L15.500 15h-7l-1.900 2a2.600 2.600 0 0 1-4.600-2l.6-4a5 5 0 0 1 4.900-4z"/><path d="M8 9.800v3M6.500 11.300h3M15.500 11.300h.01"/>',
  pencil: '<path d="M4 20h4L19 9a2.8 2.8 0 0 0-4-4L4 16z"/>',
  plus: '<path d="M12 5v14"/><path d="M5 12h14"/>',
  refresh: '<path d="M20 11a8 8 0 1 0-2.3 5.7"/><path d="M20 4v7h-7"/>',
  save: '<path d="M5 4h11l4 4v11a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1z"/><path d="M8 4v5h7V4"/><path d="M8 20v-6h8v6"/>',
  search: '<circle cx="11" cy="11" r="6.5"/><path d="m20 20-4.300-4.300"/>',
  settings: '<path d="M4 7h10M18 7h2M4 17h2M10 17h10"/><circle cx="16" cy="7" r="2"/><circle cx="8" cy="17" r="2"/>',
  tag: '<path d="M4 4h7l9 9-7 7-9-9z"/><circle cx="8.300" cy="8.300" r="1.200"/>',
  undo: '<path d="M9 7 4 12l5 5"/><path d="M4 12h10a6 6 0 0 1 6 6"/>',
  x: '<path d="M6 6l12 12"/><path d="M18 6 6 18"/>'
}
</script>
