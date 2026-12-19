import { advancedEngineFields, graphicsTabFields, postfxFields, upscalingTabFields, worldFields } from './controls'
import { t } from './i18n'
import { flushSettingWrites, saveConfig } from './persistence'
import { formatChoiceLabel, isNvidiaGpu, settingValue } from './render'
import { state } from './state'
import { type LaunchOptions, type Values } from './types'
import { views } from './views'

type GraphicsPreset = {
  launch: Partial<LaunchOptions>
  settings: Values
}

const profiles = [
  { id: 'performance', label: 'Performance', console: 'series-s', mode: 'performance', texture: '1 level down', draw: '80%', density: '65%', blur: 'off' },
  { id: 'balanced', label: 'Balanced', console: 'series-s', mode: 'quality', texture: 'full', draw: '100%', density: '100%', blur: 'default' },
  { id: 'quality', label: 'Quality', console: 'series-x', mode: 'native', texture: 'full', draw: '125%', density: '100%', blur: 'default' },
]

function presetOverrides(): [string, string][] {
  const pins = state.config.linux?.pins
  if (!pins) return []
  return (['upscaler', 'upscaler_mode', 'frame_generation'] as const)
    .flatMap(key => pins[key] ? [[key, pins[key]]] : [])
}

function upscalingPreset(nvidia: boolean, mode: string): GraphicsPreset {
  const provider = nvidia ? 'dlss' : 'fsr'
  const settings: Values = {
    upscaler: provider, upscaler_mode: mode, frame_generator: provider, frame_generation: '2x',
  }
  // Compute the writable subset once. Matching, preview and apply must agree.
  for (const [key] of presetOverrides()) delete settings[key]
  if (nvidia) settings.reflex = 'on'
  return { launch: nvidia ? { useMfgUnlocker: true } : {}, settings }
}

function graphicsPresets() {
  const nvidia = isNvidiaGpu()
  return profiles.map(profile => {
    const { launch, settings } = upscalingPreset(nvidia, profile.mode)
    launch.console = profile.console
    Object.assign(settings, {
      texture_detail: profile.texture, draw_scale: profile.draw, crowd_density: profile.density,
      traffic_density: profile.density, motion_blur: profile.blur, depth_of_field: profile.blur,
    })
    const mode = profile.mode === 'native' && !nvidia ? t('Native') : formatChoiceLabel(profile.mode)
    const description = [
      profile.console === 'series-s' ? 'Series S' : 'Series X',
      ...(presetOverrides().length
        ? [upscalingPresetLabel(nvidia, profile.mode)]
        : [t('{0} {1} + {0} FG 2×', nvidia ? 'DLSS' : 'FSR', mode), ...(nvidia ? [t('Reflex and MFG-Unlocker on')] : [])]),
      t('Textures {0}', formatChoiceLabel(profile.texture)),
      t('Draw distance {0}', profile.draw), t('Crowds and traffic {0}', profile.density),
      t('Motion blur and depth of field {0}', formatChoiceLabel(profile.blur)),
    ].join(' · ')
    return { id: profile.id, label: profile.label, description, launch, settings }
  })
}

// Preserve the player's output size, FPS cap and other independent choices.
// Track them alongside the preset so changing any graphics row also clears it.
function graphicsSnapshot(): string {
  return JSON.stringify([...graphicsTabFields, ...postfxFields, ...upscalingTabFields, ...worldFields, ...advancedEngineFields]
    .map(key => key in state.config.launch ? state.config.launch[key as keyof LaunchOptions] : settingValue(key)))
}

const snapshotKey = 'poi.graphicsPreset'
let snapshot: string | null = null
function matchesPreset({ launch, settings }: GraphicsPreset): boolean {
  if (state.hardwarePending) return false
  if (!snapshot) {
    try { snapshot = localStorage.getItem(snapshotKey) } catch { /* session only */ }
  }
  return (!snapshot || snapshot === graphicsSnapshot()) &&
    Object.entries(launch).every(([key, value]) => state.config.launch[key as keyof LaunchOptions] === value) &&
    Object.entries(settings).every(([key, value]) => settingValue(key) === value)
}

function applyPreset({ launch, settings }: GraphicsPreset, label?: string): void {
  if (Object.keys(launch).length) {
    Object.assign(state.config.launch, launch)
    void saveConfig().catch(() => undefined) // saveConfig reports the error.
  }
  for (const [key, value] of Object.entries(settings)) {
    state.pendingSettingWrites[key] = value
    if (value === 'default') delete state.values[key]
    else state.values[key] = value
  }
  void flushSettingWrites(label)
}

function applyGraphicsPreset(id: string): void {
  const preset = graphicsPresets().find(item => item.id === id)
  if (!preset || state.hardwarePending) return
  applyPreset(preset, presetOverrides().length ? preset.description : t(preset.label))
  snapshot = graphicsSnapshot()
  try { localStorage.setItem(snapshotKey, snapshot) } catch { /* session only */ }
  views.refreshSettingsViewPreservingFocus()
}

function upscalingPresetLabel(nvidia: boolean, mode = 'quality'): string {
  const overrides = presetOverrides()
  if (overrides.length) {
    const { settings } = upscalingPreset(nvidia, mode)
    const applied = ['upscaler', 'upscaler_mode', 'frame_generator', 'frame_generation']
      .filter(key => key in settings)
      .map(key => t('{0}: {1}', t(state.definitions.get(key)?.label ?? key), formatChoiceLabel(settings[key])))
    if (nvidia) applied.push(t('Reflex and MFG-Unlocker on'))
    const excluded = overrides.map(([key, value]) =>
      t('{0}: {1}', t(state.definitions.get(key)?.label ?? key), formatChoiceLabel(value)))
    return [...applied, t('Unchanged by preset · {0}', excluded.join(', '))].join(' · ')
  }
  return nvidia ? t('DLSS Quality + DLSS FG 2× + Reflex + MFG-Unlocker') : t('FSR Quality + FSR FG 2×')
}

// The Settings shortcut changes only upscaling and frame generation.
function applyBestPreset(): void {
  if (state.hardwarePending) return
  const nvidia = isNvidiaGpu()
  applyPreset(upscalingPreset(nvidia, 'quality'), upscalingPresetLabel(nvidia))
  views.refreshSettingsViewPreservingFocus()
}

// ---- Experimental: "Ultra low" -------------------------------------------------
// Pushes every quality-related field to its lowest choice for very weak PCs.
// Fields that are not about quality (display mode, HDR, vsync, gamma, frame cap)
// are left alone, and only values the engine actually offers are written.
function numericOf(choice: string): number | null {
  const m = /(\d+(?:\.\d+)?)/.exec(choice)
  return m ? Number(m[1]) : null
}

function lowestChoice(key: string): string | undefined {
  const choices = state.definitions.get(key)?.choices ?? []
  if (!choices.length) return undefined
  const off = choices.find(c => /^(off|none|disabled)$/i.test(c.trim()))
  if (off && /blur|depth|vignette|haze|edges|fov|frame_generation|reflex/i.test(key)) return off
  const down = choices.filter(c => /levels? down/i.test(c))
  if (down.length) return down.sort((a, b) => (numericOf(b) ?? 1) - (numericOf(a) ?? 1))[0]
  const sized = choices
    .map(c => ({ c, n: /^\d+x\d+$/.test(c.trim()) ? c.trim().split('x').reduce((a, b) => a * Number(b), 1) : numericOf(c) }))
    .filter((x): x is { c: string; n: number } => x.n !== null && x.c.toLowerCase() !== 'default')
  if (sized.length) return sized.sort((a, b) => a.n - b.n)[0].c
  return undefined
}

function ultraLowPreset(): GraphicsPreset {
  const settings: Values = {}
  for (const key of [...worldFields, 'resolution', 'motion_blur', 'depth_of_field', 'vignette', 'aim_vignette', 'dark_edges', 'heat_haze']) {
    const value = lowestChoice(key)
    if (value !== undefined) settings[key] = value
  }
  const nvidia = isNvidiaGpu()
  Object.assign(settings, {
    upscaler: nvidia ? 'dlss' : 'fsr', upscaler_mode: 'ultra performance', frame_generation: 'off',
  })
  for (const [key] of presetOverrides()) delete settings[key]
  for (const key of Object.keys(settings)) {
    const def = state.definitions.get(key)
    if (!def || (def.choices.length && !def.choices.includes(settings[key]))) delete settings[key]
  }
  return { launch: { console: 'series-s' }, settings }
}

function applyUltraLow(): void {
  if (state.hardwarePending) return
  applyPreset(ultraLowPreset(), t('Ultra low'))
  snapshot = graphicsSnapshot()
  try { localStorage.setItem(snapshotKey, snapshot) } catch { /* session only */ }
  views.refreshSettingsViewPreservingFocus()
}

export { applyUltraLow, ultraLowPreset, applyBestPreset, applyGraphicsPreset, applyPreset, graphicsPresets, matchesPreset, presetOverrides, upscalingPresetLabel }
