<template>
  <div class="page">
    <header>
      <button class="icon-btn" aria-label="Volver a la biblioteca" @click="emit('close')"><Icon name="back" :size="20" /></button>
      <button class="mini" title="Cambiar carátula" aria-label="Cambiar carátula" @click="changeCover"><Cover :game="game" /></button>
      <div class="title">
        <h1>{{ game.Name }}<button class="icon-btn" aria-label="Cambiar el nombre del juego" title="Cambiar nombre" @click="ask('rename')"><Icon name="pencil" :size="15" /></button></h1>
        <p>{{ game.Label }} · {{ plural(game.Count, 'copia', 'copias') }} · {{ size(game.Bytes) }}</p>
      </div>
      <div class="branches">
        <button v-for="b in branches" :key="b.Id" class="branch" :class="{ on: b.Id === h.Active }" :style="{ '--c': b.color }"
                :title="b.Id === h.Active ? 'Estás en esta rama. Pulsa para cambiarle el nombre' : 'Ir al final de esta rama'" @click="b.Id === h.Active ? ask('branch') : goTo(b.head)">
          <i />{{ b.Name }}<Icon v-if="b.Id === h.Active" name="pencil" :size="12" />
        </button>
      </div>
      <button class="btn primary" :disabled="working" @click="ask('point')"><Icon name="save" :size="16" />Guardar punto</button>
      <div class="more">
        <button class="icon-btn" aria-label="Más opciones" :aria-expanded="menu" @click.stop="menu = !menu"><Icon name="dots" /></button>
        <div v-if="menu" class="menu">
          <button @click="act({ Action: 'ignore', Key: game.Key, On: !ignored })">{{ ignored ? 'Volver a guardar este juego' : 'Dejar de guardar este juego' }}</button>
          <button v-if="game.Dirs[0]" @click="open(game.Dirs[0])">Abrir la carpeta de las partidas</button>
          <button v-if="game.Path" @click="open(game.Path)">Abrir la carpeta de las copias</button>
          <button @click="changeCover">Elegir otra carátula…</button>
          <button @click="resetCover">Volver a la carátula automática</button>
        </div>
      </div>
    </header>

    <p v-if="ignored" class="note">Este juego no se está guardando. Sus copias siguen aquí. <button class="link" @click="act({ Action: 'ignore', Key: game.Key, On: false })">Volver a guardarlo</button></p>

    <p v-if="apart" class="note apart">
      <span>Se ha jugado aquí y en {{ apart.Device }} por separado. ¿Con cuál sigues? La otra se queda en el historial.</span>
      <button class="btn" :disabled="working" @click="done(act({ Action: 'keep', Key: game.Key }, 'Sigues con la de este equipo'))">La de este equipo ({{ mineWhen }})</button>
      <button class="btn" :disabled="working" @click="done(act({ Action: 'take', Key: game.Key, Store: apart.Path, Version: apart.Version }, 'Listo. Ya puedes abrir el juego'))">La de {{ apart.Device }} ({{ when(apart.When).toLowerCase() }})</button>
    </p>

    <div class="cols">
      <section class="time" aria-label="Línea de tiempo">
        <div class="bar">
          <h2>Línea de tiempo</h2>
          <label class="only"><input v-model="marked" type="checkbox" />Solo con nombre o etiqueta</label>
          <span v-if="working" class="status"><i class="spin" />{{ store.busy || 'Un momento…' }}</span>
        </div>
        <p v-if="!g.rows.length" class="empty">Todavía no hay ninguna copia. Se hará la primera cuando el juego guarde.</p>
        <div class="graph" :style="{ height: g.rows.length * ROW + 'px' }">
          <svg :width="left" :height="g.rows.length * ROW" aria-hidden="true">
            <path v-for="(l, i) in g.lines" :key="i" :d="l.d" :stroke="l.color" />
            <template v-for="(r, i) in g.rows" :key="r.version?.Id ?? 'new'">
              <circle v-if="r.here" :cx="x(r.lane)" :cy="i * ROW + ROW / 2" r="11" :fill="color(r.lane)" opacity=".25" />
              <circle :cx="x(r.lane)" :cy="i * ROW + ROW / 2" :r="r.version && (r.version.Name || r.version.Tags.length) ? 7 : 5" :stroke="color(r.lane)" :fill="r.here && r.version ? color(r.lane) : 'var(--bg)'" />
            </template>
          </svg>
          <button v-for="r in g.rows" :key="r.version?.Id ?? 'new'" class="row" :class="{ on: r.version && r.version.Id === picked?.Id }" :style="{ height: ROW + 'px', paddingLeft: left + 8 + 'px' }"
                  :disabled="!r.version" @click="r.version && (sel = r.version.Id)" @dblclick="r.version && goTo(r.version)">
            <span class="main">
              <strong v-if="r.version">{{ r.version.Name || when(r.version.When) }}</strong><strong v-else>Rama «{{ r.branch.Name }}»</strong>
              <small v-if="r.version"><template v-if="r.version.Name">{{ when(r.version.When) }} · </template>{{ size(r.version.Bytes) }}<template v-if="r.version.Device"> · {{ r.version.Device }}</template></small>
              <small v-else>Lo próximo que juegues se guardará aquí</small>
            </span>
            <span v-for="t in r.version?.Tags" :key="t" class="tag" :style="tagStyle(t)">{{ t }}</span>
            <Icon v-if="r.version?.Protected" name="lock" :size="14" />
            <span v-if="r.head && r.version && g.lanes > 1" class="name" :style="{ '--c': color(r.lane) }">{{ r.branch.Name }}</span>
            <span v-if="r.here" class="here">Estás aquí</span>
          </button>
        </div>
      </section>

      <aside v-if="picked" :key="picked.Id" aria-label="Punto elegido">
        <h2>{{ when(picked.When) }}</h2>
        <p class="sub">Rama «{{ branchOf(picked).Name }}» · {{ size(picked.Bytes) }}<template v-if="picked.Device"> · Jugada en {{ picked.Device }}</template></p>
        <div class="go">
          <p v-if="here" class="hereline"><Icon name="check" :size="16" />El juego está en este punto</p>
          <button v-else class="btn primary" :disabled="working" @click="goTo(picked)"><Icon name="undo" :size="16" />Volver a este punto</button>
          <button v-if="!picked.Store" class="btn" :disabled="working" @click="ask('fork')"><Icon name="branch" :size="16" />Crear rama desde aquí</button>
        </div>
        <template v-if="picked.Store">
          <p v-if="picked.Name"><b>{{ picked.Name }}</b></p>
          <p v-if="picked.Note">{{ picked.Note }}</p>
          <p class="hint">Está guardada en {{ picked.Device }}. El nombre, las etiquetas y la nota se cambian allí.</p>
        </template>
        <template v-else>
        <label class="field"><span>Nombre</span><input v-model="edit.Name" class="input" maxlength="80" placeholder="Antes del jefe final" @change="save({ Name: edit.Name })" @keydown.enter="($event.target as HTMLElement).blur()" /></label>
        <div class="field"><span>Etiquetas</span><TagEditor :model-value="edit.Tags" @update:model-value="(t) => { edit.Tags = t; save({ Tags: t }) }" /></div>
        <label class="field"><span>Nota</span><textarea v-model="edit.Note" class="input" rows="3" maxlength="1000" @change="save({ Note: edit.Note })" /></label>
        <label class="prot"><input v-model="edit.Protected" type="checkbox" @change="save({ Protected: edit.Protected })" /><span>No borrar nunca<small>Los puntos con nombre, etiqueta o nota y el final de cada rama tampoco se borran.</small></span></label>
        <button v-if="linux && !atIt" class="btn del" :disabled="working" @click="ask('delete')">Borrar esta copia</button>
        </template>
      </aside>
    </div>

    <Modal v-if="dialog === 'back' && target" title="Volver a este punto" ok="Volver a este punto" @close="dialog = ''" @ok="restore(false)">
      <p>{{ game.Name }} quedará como en este punto: <b><template v-if="target.Name">{{ target.Name }}, </template>{{ when(target.When).toLowerCase() }}</b>. Lo que tienes ahora se guarda antes. Cierra el juego primero.</p>
      <label v-if="!targetHead && !target.Store" class="field"><span>Después de este punto hay más copias. Lo que juegues irá a una rama nueva:</span><input v-model="name" class="input" maxlength="40" /></label>
      <p v-else-if="!target.Store && branchOf(target).Id !== h.Active">Seguirás en la rama «{{ branchOf(target).Name }}».</p>
      <p v-if="game.System === 'steam'" class="hint">Si Steam pregunta por la nube al abrirlo, elige los archivos de este {{ linux ? 'equipo' : 'PC' }}.</p>
      <p v-if="game.Synced" class="hint">Esta carpeta está sincronizada con otro equipo: allí también quedará como en este punto. Cierra el juego en los dos.</p>
    </Modal>
    <Modal v-if="dialog === 'fork' && picked" title="Crear una rama" ok="Crear rama" @close="dialog = ''" @ok="restore(true)">
      <p>Para probar otro camino sin tocar el que llevas. El juego quedará como en este punto (<b>{{ when(picked.When).toLowerCase() }}</b>) y lo que juegues se guardará en la rama nueva. Cierra el juego primero.</p>
      <p v-if="game.Synced" class="hint">Esta carpeta está sincronizada con otro equipo: allí también quedará como en este punto. Cierra el juego en los dos.</p>
      <label class="field"><span>Nombre de la rama</span><input v-model="name" class="input" maxlength="40" /></label>
    </Modal>
    <Modal v-if="dialog === 'delete' && picked" title="Borrar esta copia" ok="Borrar" @close="dialog = ''" @ok="done(act({ Action: 'delete', Key: game.Key, Version: picked.Id }, 'Copia borrada'))">
      <p>Se borra para siempre la copia de <b>{{ when(picked.When).toLowerCase() }}</b>. Las partidas que tiene ahora el juego no cambian.</p>
    </Modal>
    <Modal v-if="dialog === 'point'" title="Guardar punto" ok="Guardar" @close="dialog = ''" @ok="point">
      <label class="field"><span>Nombre</span><input v-model="name" class="input" maxlength="80" placeholder="Antes del jefe final" /></label>
      <div class="field"><span>Etiquetas</span><TagEditor v-model="tags" /></div>
    </Modal>
    <Modal v-if="dialog === 'branch'" title="Nombre de la rama" ok="Cambiar" @close="dialog = ''" @ok="done(act({ Action: 'branch', Key: game.Key, Branch: h.Active, Name: name }))">
      <label class="field"><span>Nombre</span><input v-model="name" class="input" maxlength="40" /></label>
    </Modal>
    <Modal v-if="dialog === 'rename'" title="Nombre del juego" ok="Cambiar" @close="dialog = ''" @ok="rename">
      <label class="field"><span>Nombre</span><input v-model="name" class="input" list="titles" maxlength="100" /></label>
      <datalist id="titles"><option v-for="t in titles" :key="t" :value="t" /></datalist>
      <p class="hint">La carátula se busca con este nombre.</p>
    </Modal>
  </div>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue'
import * as api from '../lib/api'
import { linux } from '../lib/platform'
import type { Game, Version } from '../lib/api'
import { plural, size, tagStyle, when } from '../lib/format'
import { color, graph, LANE, ROW, x } from '../lib/graph'
import { act, refreshCover, store, toast } from '../lib/store'
import Cover from '../components/Cover.vue'
import Icon from '../components/Icon.vue'
import Modal from '../components/Modal.vue'
import TagEditor from '../components/TagEditor.vue'

const props = defineProps<{ game: Game }>()
const emit = defineEmits<{ close: [] }>()

const h = ref<api.History>({ Versions: [], Branches: [], At: null, Active: 'main' })
const sel = ref<string | null>(null)
const marked = ref(false)
const menu = ref(false)
const pending = ref(false)
const dialog = ref<'' | 'back' | 'fork' | 'point' | 'branch' | 'rename' | 'delete'>('')
const name = ref('')
const tags = ref<string[]>([])
const titles = ref<string[]>([])
const target = ref<Version | null>(null)
const edit = reactive({ Name: '', Tags: [] as string[], Note: '', Protected: false })

const working = computed(() => pending.value || !!store.busy)
const ignored = computed(() => store.ignored.includes(props.game.Key))
const g = computed(() => graph(h.value, marked.value ? (v) => !!(v.Name || v.Tags.length || v.Note) : undefined))
const left = computed(() => x(g.value.lanes - 1) + LANE)
const picked = computed(() => h.value.Versions.find((v) => v.Id === sel.value) ?? h.value.Versions.find((v) => v.Id === h.value.At) ?? h.value.Versions[0])
const head = (branch: string) => h.value.Versions.find((v) => v.Branch === branch && !v.Store)
/** in it, and with no branch waiting to be played */
const here = computed(() => picked.value?.Id === h.value.At && !!head(h.value.Active))
const atIt = computed(() => picked.value?.Id === h.value.At)
const targetHead = computed(() => !!target.value && head(target.value.Branch)?.Id === target.value.Id)
const apart = computed(() => store.apart[props.game.Key])
const mineWhen = computed(() => { const v = h.value.Versions.find((v) => v.Id === h.value.At); return v ? when(v.When).toLowerCase() : 'ahora' })
const branchOf = (v: Version) => h.value.Branches.find((b) => b.Id === v.Branch) ?? { Id: v.Branch, Name: v.Branch, From: null }
const branches = computed(() => (h.value.Branches.length < 2 ? [] : h.value.Branches.map((b) => ({ ...b, head: head(b.Id), color: color(g.value.rows.find((r) => r.branch.Id === b.Id)?.lane ?? 0) }))))

watch(() => [props.game.Key, store.rev], async () => { h.value = await api.history(props.game) }, { immediate: true })
// what is being written is not lost when something repaints: only when another point is chosen
watch(() => picked.value?.Id, () => { const v = picked.value; if (v) Object.assign(edit, { Name: v.Name, Tags: [...v.Tags], Note: v.Note, Protected: v.Protected }) }, { immediate: true })

function save(change: Partial<Pick<Version, 'Name' | 'Tags' | 'Note' | 'Protected'>>) {
  const v = picked.value
  if (!v) return
  Object.assign(v, change)   // seen at once; the tool writes it right after
  void act({ Action: 'edit', Key: props.game.Key, Version: v.Id, ...change })
}
const nextBranch = () => `Rama ${h.value.Branches.length + 1}`
function ask(d: 'fork' | 'point' | 'branch' | 'rename' | 'delete') {
  menu.value = false
  name.value = d === 'fork' ? nextBranch() : d === 'branch' ? h.value.Branches.find((b) => b.Id === h.value.Active)?.Name ?? '' : d === 'rename' ? props.game.Name : ''
  tags.value = []
  dialog.value = d
  if (d === 'rename') void api.knownTitles().then((t) => (titles.value = t)).catch(() => {})
}
function goTo(v?: Version) {
  if (!v || working.value) return
  if (v.Id === h.value.At && head(h.value.Active)) return
  target.value = v
  name.value = nextBranch()
  dialog.value = 'back'
}
async function done(work: Promise<boolean>) {
  dialog.value = ''
  pending.value = true
  try { return await work } finally { pending.value = false }
}
async function restore(fork: boolean) {
  const v = fork ? picked.value : target.value
  if (!v) return
  if (v.Store) {
    if (await done(act({ Action: 'take', Key: props.game.Key, Store: v.Store, Version: v.Version! }, 'Listo. Ya puedes abrir el juego'))) sel.value = null
    return
  }
  const ok = await done(act({ Action: 'restore', Key: props.game.Key, Version: v.Id, Branch: fork || !targetHead.value ? name.value : undefined, Fork: fork }, fork ? 'Rama creada. Ya puedes abrir el juego' : 'Listo. Ya puedes abrir el juego'))
  if (ok) sel.value = v.Id
}
async function point() {
  if (await done(act({ Action: 'backup', Key: props.game.Key, Name: name.value.trim(), Tags: tags.value }, 'Punto guardado'))) sel.value = null
}
async function rename() {
  if (await done(act({ Action: 'rename', Key: props.game.Key, Name: name.value }))) await refreshCover(props.game)
}
async function changeCover() {
  menu.value = false
  try {
    const p = await api.pickImage()
    if (p) { await api.setCover(props.game, p); await refreshCover(props.game) }
  } catch (e) { toast(String(e), true) }
}
async function resetCover() {
  await api.setCover(props.game, null).catch((e) => toast(String(e), true))
  await refreshCover(props.game)
}
const open = (p: string) => api.openDir(p).catch((e) => toast(String(e), true))

const click = () => (menu.value = false)
const key = (e: KeyboardEvent) => { if (e.key === 'Escape') { if (dialog.value) dialog.value = ''; else if (menu.value) menu.value = false; else if (!(e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement)) emit('close') } }
onMounted(() => { window.addEventListener('click', click); window.addEventListener('keydown', key) })
onBeforeUnmount(() => { window.removeEventListener('click', click); window.removeEventListener('keydown', key) })
</script>

<style scoped>
.del { margin-top: 18px; }
.page { display: flex; flex-direction: column; height: 100%; }
header { display: flex; align-items: center; gap: 14px; padding: 14px 20px 14px 14px; border-bottom: 1px solid var(--line); background: var(--surface); }
.mini { width: 48px; flex: none; padding: 0; border: 0; background: none; cursor: pointer; border-radius: 6px; }
.mini :deep(.cover) { border-radius: 6px; }
.mini :deep(.none) { padding: 6px; } .mini :deep(.none span) { display: none; }
.title { min-width: 160px; flex: 1; }
h1 { font-size: 19px; line-height: 1.25; margin: 0; display: flex; align-items: center; gap: 4px; }
.title p { margin: 2px 0 0; color: var(--muted); font-size: 13px; }
.branches { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 6px; max-width: 44%; max-height: 66px; overflow: auto; }
.branch { display: inline-flex; align-items: center; gap: 6px; height: 28px; padding: 0 10px; border-radius: 99px; border: 1px solid var(--line); background: none; font-size: 12.5px; font-weight: 600; cursor: pointer; color: var(--muted); }
.branch i { width: 8px; height: 8px; border-radius: 50%; background: var(--c); }
.branch.on { border-color: var(--c); color: var(--text); }
.branch:hover { background: var(--surface-2); }
.more { position: relative; }
.menu { position: absolute; right: 0; top: 36px; z-index: 5; width: 260px; padding: 6px; border-radius: 10px; border: 1px solid var(--line); background: var(--surface); box-shadow: 0 8px 28px rgba(0, 0, 0, .22); display: grid; }
.menu button { border: 0; background: none; text-align: left; padding: 8px 10px; border-radius: 7px; cursor: pointer; }
.menu button:hover { background: var(--surface-2); }
.note { margin: 0; padding: 9px 20px; background: var(--warn-soft); font-size: 13px; }
.apart { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; }
.apart span { flex: 1 1 300px; }
.cols { flex: 1; display: grid; grid-template-columns: 1fr 316px; min-height: 0; }
.time { overflow: auto; padding: 0 16px 24px 20px; }
.bar { position: sticky; top: 0; z-index: 2; display: flex; align-items: center; gap: 18px; padding: 16px 0 10px; background: var(--bg); }
h2 { font-size: 15px; margin: 0; }
.only { display: flex; align-items: center; gap: 7px; color: var(--muted); font-size: 13px; cursor: pointer; }
.status { margin-left: auto; color: var(--muted); font-size: 13px; display: flex; align-items: center; gap: 8px; }
.graph { position: relative; }
svg:not(.icon) { position: absolute; left: 0; top: 0; pointer-events: none; z-index: 1; }
path { fill: none; stroke-width: 2.5; stroke-linecap: round; }
svg:not(.icon) circle { stroke-width: 2.5; }
.row { display: flex; align-items: center; gap: 8px; width: 100%; padding: 0 12px 0 0; border: 0; border-radius: 9px; background: none; cursor: pointer; text-align: left; color: var(--text); }
.row:hover:not(:disabled) { background: var(--surface-3); }
.row.on { background: var(--accent-soft); }
.row:disabled { cursor: default; }
.main { flex: 1; min-width: 0; display: grid; }
.main strong { font-size: 14px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.main small { color: var(--muted); font-size: 12px; }
.name { font-size: 12px; font-weight: 600; color: var(--c); white-space: nowrap; }
.here { font-size: 12px; font-weight: 700; padding: 3px 9px; border-radius: 99px; background: var(--accent); color: var(--on-accent); white-space: nowrap; }
aside { border-left: 1px solid var(--line); background: var(--surface); padding: 18px 18px 24px; overflow: auto; display: flex; flex-direction: column; gap: 16px; }
.sub { margin: -12px 0 0; color: var(--muted); font-size: 13px; }
.go { display: grid; gap: 8px; } .go .btn { justify-content: center; }
.hereline { display: flex; align-items: center; gap: 7px; margin: 0; font-weight: 600; color: var(--ok); }
.prot { display: flex; gap: 9px; align-items: flex-start; font-weight: 600; font-size: 13px; cursor: pointer; }
.prot small { display: block; font-weight: 400; color: var(--muted); margin-top: 2px; line-height: 1.4; }
.empty { color: var(--muted); padding: 30px 0; }
@media (max-width: 980px) { .cols { grid-template-columns: 1fr 270px; } .branches { max-width: 34%; } }
</style>
