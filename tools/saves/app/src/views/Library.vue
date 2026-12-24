<template>
  <div class="lib">
    <aside>
      <div class="brand"><img src="/mark.svg" alt="" width="28" height="28" /><strong>Partidas</strong></div>
      <nav aria-label="Plataformas">
        <button :class="{ on: !platform && !tag }" @click="platform = tag = ''">Todos<span>{{ playable.length }}</span></button>
        <button v-for="p in platforms" :key="p.name" :class="{ on: platform === p.name }" @click="(platform = p.name), (tag = '')">{{ p.name }}<span>{{ p.count }}</span></button>
        <template v-if="tags.length">
          <h3>Etiquetas</h3>
          <button v-for="t in tags" :key="t.name" :class="{ on: tag === t.name }" @click="(tag = t.name), (platform = '')"><i class="dot" :style="tagStyle(t.name)" />{{ t.name }}<span>{{ t.count }}</span></button>
        </template>
      </nav>
      <button class="btn ghost conf" @click="emit('settings')"><Icon name="settings" />Ajustes</button>
    </aside>

    <main>
      <header>
        <label class="search"><Icon name="search" :size="16" /><input v-model="query" type="search" placeholder="Buscar un juego" aria-label="Buscar un juego" /></label>
        <span class="status">
          <template v-if="store.busy"><i class="spin" />{{ store.busy }}</template>
          <template v-else-if="store.lastScan">Repasado {{ when(store.lastScan).toLowerCase() }}</template>
        </span>
        <button class="btn" :disabled="!!store.busy" @click="act({ Action: 'scan' }, 'Todas las partidas están guardadas')"><Icon name="refresh" :size="16" />Guardar todo</button>
      </header>

      <p v-if="store.error && !store.busy" class="error">{{ store.error }}</p>
      <div class="scroll">
        <p v-if="!shown.length" class="empty">{{ query ? 'Ningún juego coincide.' : store.busy ? 'Buscando tus partidas…' : 'Todavía no se ha encontrado ninguna partida.' }}</p>
        <section v-for="s in shown" :key="s.name">
          <h2>{{ s.name }}<span>{{ s.games.length }}</span></h2>
          <div class="grid">
            <button v-for="g in s.games" :key="g.Key" class="card" :class="{ off: store.ignored.includes(g.Key) }" @click="emit('open', g.Key)">
              <Cover :game="g" />
              <strong :title="g.Name">{{ g.Name }}</strong>
              <small v-if="store.apart[g.Key]" class="pick">Elige con cuál seguir</small>
              <small v-else>{{ store.ignored.includes(g.Key) ? 'No se guarda' : g.Last ? when(g.Last) : 'Sin copias' }}</small>
              <small class="meta">{{ plural(g.Count, 'copia', 'copias') }}<template v-if="g.Branches > 1"> · {{ g.Branches }} ramas</template></small>
              <div v-if="g.Tags.length" class="chips"><span v-for="t in g.Tags.slice(0, 2)" :key="t" class="tag" :style="tagStyle(t)">{{ t }}</span></div>
            </button>
          </div>
        </section>
      </div>
    </main>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue'
import type { Game } from '../lib/api'
import { fold, plural, tagStyle, when } from '../lib/format'
import { act, games, store } from '../lib/store'
import { platform, query, tag } from '../lib/filters'
import Cover from '../components/Cover.vue'
import Icon from '../components/Icon.vue'

const emit = defineEmits<{ open: [string]; settings: [] }>()
/** the emulators' user profiles are kept too, but they are not games */
const OTHER = 'Perfiles de los emuladores'
const playable = computed(() => games.value.filter((g) => g.Kind === 'game'))
const count = (names: string[]) => {
  const m = new Map<string, number>()
  for (const n of names) m.set(n, (m.get(n) ?? 0) + 1)
  return [...m].map(([name, count]) => ({ name, count }))
}
const platforms = computed(() => count(playable.value.map((g) => g.Platform)).sort((a, b) => b.count - a.count || a.name.localeCompare(b.name)))
const tags = computed(() => count(playable.value.flatMap((g) => g.Tags)).sort((a, b) => b.count - a.count))
const shown = computed(() => {
  const q = fold(query.value.trim())
  const ok = (g: Game) => (!q || fold(`${g.Name} ${g.Label}`).includes(q)) && (!tag.value || g.Tags.includes(tag.value))
  const by = (a: Game, b: Game) => (b.Last ?? '').localeCompare(a.Last ?? '') || a.Name.localeCompare(b.Name)
  const list = platforms.value.filter((p) => !platform.value || p.name === platform.value)
    .map((p) => ({ name: p.name, games: playable.value.filter((g) => g.Platform === p.name && ok(g)).sort(by) }))
  if (!platform.value && !tag.value) list.push({ name: OTHER, games: games.value.filter((g) => g.Kind === 'system' && ok(g)) })
  return list.filter((s) => s.games.length)
})
</script>

<style scoped>
.lib { display: grid; grid-template-columns: 216px 1fr; height: 100%; }
aside { display: flex; flex-direction: column; padding: 18px 12px 12px; border-right: 1px solid var(--line); background: var(--surface); min-height: 0; }
.brand { display: flex; align-items: center; gap: 10px; padding: 0 8px 16px; font-size: 17px; }
nav { flex: 1; overflow: auto; display: grid; align-content: start; gap: 2px; }
nav button { display: flex; align-items: center; gap: 8px; height: 34px; padding: 0 10px; border: 0; border-radius: 8px; background: none; cursor: pointer; font-weight: 600; color: var(--muted); text-align: left; }
nav button span { margin-left: auto; font-weight: 500; font-size: 12px; color: var(--faint); font-variant-numeric: tabular-nums; }
nav button:hover { background: var(--surface-2); color: var(--text); }
nav button.on { background: var(--accent-soft); color: var(--accent-text); }
nav h3 { margin: 16px 10px 4px; font-size: 12px; color: var(--faint); }
.conf { justify-content: flex-start; color: var(--muted); }
main { display: flex; flex-direction: column; min-width: 0; min-height: 0; }
header { display: flex; align-items: center; gap: 14px; padding: 14px 24px; border-bottom: 1px solid var(--line); }
.search { display: flex; align-items: center; gap: 8px; flex: 0 1 320px; height: 36px; padding: 0 12px; border: 1px solid var(--line); border-radius: 9px; background: var(--surface); color: var(--faint); }
.search:focus-within { border-color: var(--accent); }
.search input { flex: 1; min-width: 0; border: 0; outline: 0; background: none; color: var(--text); font: inherit; }
.status { margin-left: auto; color: var(--muted); font-size: 13px; display: flex; align-items: center; gap: 8px; }
.scroll { flex: 1; overflow: auto; padding: 8px 24px 32px; }
section h2 { font-size: 16px; margin: 20px 0 12px; display: flex; gap: 8px; align-items: baseline; }
section h2 span { font-size: 13px; font-weight: 500; color: var(--faint); }
.grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(136px, 1fr)); gap: 20px 16px; }
.card { display: flex; flex-direction: column; border: 0; background: none; padding: 0; text-align: left; cursor: pointer; border-radius: 10px; min-width: 0; outline-offset: 4px; }
.card .cover { box-shadow: var(--shadow); transition: transform .16s ease-out; }
.card:hover .cover { transform: translateY(-3px); }
.card strong { margin-top: 9px; font-size: 13.5px; line-height: 1.3; display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; overflow-wrap: anywhere; }
.card small { color: var(--muted); font-size: 12px; margin-top: 2px; }
.card .pick { color: var(--accent-text); font-weight: 600; }
.card .meta { color: var(--faint); margin-top: 0; }
.card.off .cover { opacity: .45; }
.chips { display: flex; flex-wrap: wrap; gap: 4px; margin-top: 6px; }
.error { margin: 0; padding: 9px 24px; background: var(--warn-soft); font-size: 13px; }
.empty { color: var(--muted); padding: 40px 0; text-align: center; }
</style>
