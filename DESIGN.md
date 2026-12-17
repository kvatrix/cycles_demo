# Existing native ImGui interface

Enhanced visuals sits between Animations and Settings. A single master switch
previews the configured effects during demo playback. Keep the existing 32 px
tabs, 24 px checkbox/selector rows, 42% field keyline and 8 px gap. Two columns
at 520 px content width, one column below. Scene and model effects use the
left column, the six particle groups and dynamic lights the right. Expand
Night mode, Sky and Volumetric fog controls inline; Dynamic lights opens a
360 px settings popup. Off keeps saved parameters. Defaults keep the original
demo. Show missing render support next to the affected controls.

Visuals → Custom ragdoll physics reveals Ragdoll seed (0–9999) immediately
below it. Use the existing 42% label keyline and integer input with −/+ steps.
The value selects a repeatable fall, including for a paused cached death.
Below the input, use one existing dim status line for the submitted seed
and body count, or a rewind instruction if only native bodies are visible.
Ragdoll type follows the seed: Physics or Baked clip + physics. The latter
reveals Clip, Blend in, Blend out and Strength with the existing selector
and slider keylines. List the built-in takes before optional SourceMVM banks.
Show the fallback inline when a saved external bank is missing.
Blend in is in seconds. Blend out is the percentage of the clip reserved
for the transition to physics, 0–100%, default 15%.
Player scopes only Clip, independently of skin selection. All players sets
the default; Inherit removes an override. The centered gallery shows up to
five columns of Blender thumbnails, 8 px gaps, accent selection and looping
10 fps playback on hover or keyboard focus. Blend and strength remain shared.

Lens flares & lights opens a movable 376 px inspector against the left edge.
Placement temporarily replaces it with a cancel strip, leaving the full demo
available for picking. The selected source has a square and labelled handles;
others have circles. Hide all handles outside this workspace. Esc cancels,
Delete removes the current source, Back returns to Visuals. SourceMVM auto
flare has Look / Detail tabs and independent 8 and 6 colour palettes.
Visuals / World places Fisheye after Camera shake, above World colour.
Expand Projection, Strength, Scene zoom, Vignette and Chromatic aberration
inline. Circular adds Lens size and independent horizontal and vertical
stretch. Show Asymmetry only with aberration. Use existing 42% keylines,
press feedback and Reset; scroll the two Visuals cards together above the
tick status. Keep the inspector and handles undistorted.
Fisheye runs on the full-resolution scene before HUD drawing. After four
missed scene passes show a dim status below the toggle; never warp the HUD
as a fallback. The oval uses the available sensor width before stretching.
Camera shake follows Camera sway in Visuals. Its amplitude, frequency,
fine detail, seed, camera-local offsets, angles and FOV expand inline.

cycles_demo: Skins / Players scopes Agent, Knife, Skin and Gloves to the selected
player. Gloves and Agents open the shared gallery directly. Family previews
open compatible glove finishes. Seed and wear use inspector slider rows,
scoped by player and finish. Native Hard Knuckle variants without
a paint kit omit these controls. Ctrl+wheel over a closed combo selects the
previous/next row, clamped at the ends; an ordinary wheel scrolls the menu.
Animation banks are Original, mazafaka_strike and CS2 2025; Critical Ops is absent.
Animations also has a Grenades section: COD grenade animations (off by default),
Pull pin (CS2/COD), and LMB / LMB + RMB / RMB (CS2/Frag/Flash).
These inherit the same checkbox/combo rows, keylines, spacing and feedback.
They select the COD12 clips used by Cycles for HE, flash and smoke; the recorded
POV supplies throw strength. Gun/knife overrides remain independently active.
Validated 29.11 in the existing 1280×720 game window: checkbox off/on,
Pull pin CS2/COD popup and all three throw selectors, with state read back from
Rust. Capture: verification/grenade-menu-checked.png. Four combo boxes share
x=674…1005 and centres y=430/458/486/514 (28 px pitch); last control ends at
y=524 inside the panel ending y=536. Labels share x=434. No clipped text or
control overlap in these states. The block inherits existing ImGui feedback;
screen-reader and reduced-motion validation have not been performed.
15.12 — Skin library. Skins keeps Player and Knife in labelled rows.
Browse skins, Gloves and Agents share a 28 px row with 8 px gaps. Agent
portraits select immediately, with reset in Agents; assigned portraits reopen
Agents. Browse skins opens a centred searchable model gallery;
Weapons / Knives / Gloves / Agents / Assigned filter the models. The knife button opens Knives
directly. A model opens only its finishes. The inspector shows the selected
preview, finish, pattern seed, wear, parameter reset and removal. Assigned
thumbnails on the main page reopen that inspector directly. Browsing does
not equip anything; choosing a finish applies immediately, and Done closes.
Use model names rather than internal codes. Missing artwork keeps the label
and a visible unavailable state. Previous knife finishes survive model changes.
The modal is at most 920×620, with 12 px outer inset, 8 px gaps, 28 px actions,
an adaptive 1–5 column grid (minimum tile width 144, height 120, radius 6,
8 px inset), 260 px inspector and 56 px assignment rows. Use Theme frame,
hover, accent, text and dim roles, existing 14/s hover response and immediate
press feedback. Selection uses an outline plus a check. Settings has paired
Save config / Load config buttons with an inline result; saving is explicit.
Absent targets keep their selection through seek; the roster labels an unavailable
target. Animations has one global bank, an optional bank per weapon and independent
Draw, Inspect, Reload and Attack rows. Each checkbox inherits when off; choosing
a bank in its adjacent selector enables the override. All use the existing
24 px row and 42% / 58% label and value columns. Visuals / World has the single
Custom ragdoll physics toggle, capturing before death for the independent posed
copy with stock fallback on unprofiled models. Enable before death; pause holds
the solved pose and disabling restores the recorded bodies. Live Mirage validation
on 28.11 covered Phoenix and SAS, three simultaneous copies, two playback speeds,
seek, reset and unload/reload; the inspected fall frames had no bind-pose exposure.
The original body and its AO are hidden only after the posed copy emits colour
primitives. It also holds Camera sway (POV roll), world colour and Sun & Shadows.
World material replacement is no longer an editor action. The existing checkbox,
colour swatch and labelled slider roles control native sunlight separately
from the sun-disc material; animation follows the demo tick. Settings
uses the same sidebar item, 24 px key-binding rows (primary/alternative),
two 26 px Save/Reset actions and the base's full-width 28 px Unload.
Bindings are explicit-save only. Agent selection has a filter and a real
inventory portrait in the inherited tooltip, 192 px square; hovering never
selects an agent. No new palette or motion tokens.

28.11 native-paint verification: live 1280×720 CS2 clicks opened Weapon → Knife,
the knife model selector and each model's compatible Skin list. Stock CT correctly
showed a disabled No compatible finish row. Ctrl+click entered seed 661 and wear
0.900; both reached the native item. Karambit Case Hardened and Bayonet Fade kept
independent parameters across model changes. Inspected current full-size captures:
shared label/value keylines, unclipped captions, controls and popup padding.
Other viewport sizes and assistive-technology access were not checked in this pass.

28.11 playback follow-up: the existing 1280×720 layout fits both glove parameter
rows without clipping. Real mouse/keyboard checks passed Ctrl+wheel, no-Ctrl
wheel, the last-entry clamp, and numeric seed 661 / wear 0.900 entry. The bank
caption mazafaka_strike fits the shared value column. Glove seed/wear and return
to the same parameters were verified in both views. Both first-person hands and
world-space hands were checked over continuous rendered frames, not just paused
screenshots. Corpse display uses fractional demo time; .02x playback produced
nine different poses within a single demo tick and held its pose on pause.

Weapon and knife assignments have the same owner in the HUD and in third-person
views. The renderer chooses the compatible world geometry without another menu
setting. A missing compatible world rig retains the recorded weapon. An HD or
Legacy finish selects only the matching body mesh; a hidden body stays hidden.

Standalone editor: the existing menu and settings are available before demo
playback as well as in-game. World/player changes remain playback-only.
Settings reports a missing native connection only when a stage is not ready;
an unmodified HLAE does not provide the editor's input or rendering callbacks.
The same sidebar, key capture, tooltip and Unload controls are retained.

27.11-019 block layout: feature-card titles are drag handles with Ctrl+LMB.
Retain the existing title height, fonts and card density. Native ImGui owns
capture, tooltip and drop delivery; Rust owns per-page order, column assignment,
insertion geometry and serialization. Drops insert above/below cards or into an
empty adjacent column. Columns use the existing HalfWidth and 12 px gap; cards
stack with the same 12 px gap. The insertion marker is a 4 px Accent line clipped
to the content viewport. Within 24 px of the viewport top/bottom, an active drag
scrolls at 360 logical px/s. Escape or dropping outside cancels without a change.
Header context menu supplies Move up/down, Other column and Reset page layout.
Each main tab and each Visuals page has its own order; values and binds remain
attached to their original controls. The config stores `menu_card_layout` only
through its existing explicit Save action; old configs use the source layout.

Sidebar divider is editable only in Settings. There its resting line is Accent
45%, hover 65%, held 80%; outside Settings it is the ordinary Border and has no
resize cursor or drag action. Capture uses absolute pointer position plus the
original grab offset, so reversing after a width limit does not accumulate drift.
Border double-click resets only the clicked axis to its initial dimension,
keeping the opposite border and the orthogonal position/size. Corner double-click
still resets both dimensions. Menu DPI is not changed by either operation.
Validation targets: live Ctrl-drag reorder/cross-column/empty-column, cancel,
popup/search after moving, config reload; divider drag/limits at scaled DPI and
all four outer borders with non-default dimensions. Production WARP passed
Ctrl-drag to the top and across columns, Escape, default restore and serialized
reload at 260/400 px on the three desktop viewports. Rust covers empty-column
targeting and page isolation. WARP passed Settings-only divider interaction,
absolute limit/reversal and all four border resets from 1000×800. The moved
Movement and grouped Settings captures were inspected. Live CS2 remains unverified.

Skins 019: remove STATUS card including Apply again and its obsolete client-only
hint. Keep weapon/model/skin selectors visible. Finish (key colors, wear, seed,
name), Arm visibility, Material effects, Animations and Import skin are labelled
24 px rows with the same adjacent gear, not artificial enable toggles. Glove,
agent, graffiti and global-animation parameters use the same settings panels.
Settings: Appearance, Menu keys, Diagnostics, notification sound/preview and ESP
typography are grouped behind gears. Developer cards split into Movement
diagnostics, Feature logs, Movement labs, Renderer probes, Recordings and hook/
silent diagnostics. Existing recording disclosures stay with their controls;
opening a panel never starts a recording. Config management remains directly
accessible. All panels use the established padding, bounds, scrolling and Escape.

27.11-018 chrome and Scripts: main-window corner radius defaults to 0, with a
saved 0–16 px Corner rounding slider. Internal cards/popups keep their existing
8 px radius and inputs/tabs 4 px. The sidebar divider has an 8 px hit strip,
1 px Border line at rest, Accent at 45% on hover / 80% while dragging and the
native horizontal-resize cursor. Width defaults to 160 px, configured 140–300 px;
Rust limits the displayed width to preserve 476 px for the content region.
Double-click restores 160 px. Settings supplies the same width as a slider;
both settings use the ordinary explicit config Save and right-click Reset.
Native resize grips, separators, focus, tabs and text selections inherit the
menu accent instead of ImGui's default blue.
Settings and feature-list popups use the same 12×10 px padding and 4 px row gap
as cards, leaving clearance for slider knobs at both endpoints. Short selector
lists retain the existing 6 px padding / 2 px row gap / 5 px popup radius.

Scripts inherits the dense menu art direction: Segoe UI, dark CardBg workspace
panes, Border separators, shared 12×10 px content padding, 4 px row gap and 26 px
actions. File selection uses the existing TabItem feedback; long names remain
available in hover text. Editor action columns adapt from 3 to 1 based on measured
captions, with equal widths and the existing 8 px column spacing. Source input
uses the inherited Frame fill; native Source/Controls/Console and Scripts/Chat
tabs use accent selection and the menu's frame colors. File selection, drafts,
actions and Chat retain their existing behavior. No new animation language:
reuse shared button/tab press, hover and focus responses; resizing follows the
pointer immediately. Matrix includes 640×484 and 780×640 windows, three desktop
viewports and 75/100/150/200% requested DPI (effective scale viewport-limited).

27.11-018 compact pass: preserve the native dense-tool typography, colours, 24 px
hit rows and existing check/hover motion. Shared card item gap is 4 px, padding
12×10 px; slider caption-to-track gap is 2 px. Rust `menu_layout` owns these
values; ImGui is the rendering bridge. Removals (8) and Movement drawing overlays
(7) use one labelled multi-choice dropdown each.
Summary: None, selected / total, or All (total). Each actual Feature row retains
its bind popup, swatch and dependent settings. Popup width is at least 256 px
(existing bind-popup content + padding); maximum height 75% of viewport, scrolling
as needed. Close outside/Escape; selecting a checkbox stays open. Global search
opens the containing dropdown once without changing settings. Nonessential
setting explanations move to hover help; errors, recording disclosures and
operational warnings stay inline or inside their owning settings popup.
Matrix: 260/400 px cards, 1280×720, 1920×1080, 3440×1440. Production ImGui/WARP
fixture passed independent toggles, all affected settings gears, bounds, Escape,
search-to-popup and Reset. Current narrow/wide captures inspected.

Penetration crosshair: the card contains only its Feature row and adjacent 24 px
gear button (8 px gap). Settings popup remains available with the feature off.
One Style selector: 3D square / 2D square / Circle / Crosshair gap / Native tint.
Below it, show only that style's size or tick length + edge gap; Native tint
inherits game shape/size. Existing config fields round-trip without changing
the master bind. The former 2D bind no longer changes style at runtime.

Name & Clan tag: disabled features show only their checkbox. Enabled features
reveal one text field and an adjacent gear sharing its row, using the same
24 px settings-button role and 8 px gap. Name's gear opens the match-player
picker with filtering; Clan tag's gear holds Animation, Frame time, Separator.
Disabling or dismissing retains text, animation values and the master bind.

HUD: Spectator list, Team damage, Hit sound and Kill sound expose their existing
settings through the same adjacent gear. Colour swatches stay on the feature
row; scale/filter, sound/volume and explanatory content live inside the popup.
Media player has no secondary controls and retains just its toggle with hover
help. Opening any settings popup does not enable the corresponding feature.

Watermark: only the master checkbox and settings gear remain in the card.
Scale, HUD displacement and the eight content toggles live directly in that
popup. The reset-to-top-right button is removed as requested; drag placement
and its saved position are retained.

Indicators: each of Velocity, Velocity graph, Keystrokes and Movement binds has
its own settings gear. Viewmodel: Custom viewmodel, Camera FOV and Viewmodel
shake do likewise. FineDrag call sites now render the common labelled Slider,
including ADS; +/- controls are removed. Ctrl+click numeric input and Shift
fine dragging retain the shared slider behavior; label ID suffixes are hidden.
Settings popups use Rust-computed work-area bounds with 8 px safe margins,
including bottom/right anchors, and inherited scrolling rather than clipping.

Per-control Reset is a right-click menu action on shared sliders, colour swatches,
text fields, boolean rows and mapped selectors. Feature rows keep their existing
bind popup and add Reset, restoring that Feature's built-in enabled/key/mode/latch.
The native config bridge publishes immutable initial defaults to Rust before the
first profile load. A loaded/edited value never replaces a built-in default;
reset does not save a config or touch neighboring settings. Controls without a
registered built-in default keep Reset disabled. Navigation-only selectors do
not invent a setting default. Production click checks passed Feature enabled/key,
SharedControl float, color, boolean, text, mapped material and Pen style resets.
Rust tests cover immutable defaults, material IDs and color-channel defaults.

Chrome/Scripts production-fragment WARP checks passed sidebar dragging/cursor,
width retention through window resize, 0/16 px radius, adaptive action geometry
and retained drafts across file selection. Two window sizes, three desktop
viewports, requested DPI 75/100/150/200% with viewport limits. Current Scripts
780×640 and 640×484 captures inspected: common palette/keylines, equal button
spacing, clipping for long filenames with hover text, no default blue controls.
Feedback inherits the real Widgets press/selection renderer; the web motion
probe does not apply to native ImGui. Actual CS2 input and full-menu rendering
remain a separate live check.

Aim down sights, Rare animations, Kill cam and Free camera now use the same
single master row + gear pattern. Their settings remain editable when off and
long panels scroll within the viewport. Rare-animation developer seed fields
use full-width numeric input with labels above (no +/-); roll help is a tooltip.

Movement: all features with secondary controls now use master row + gear, including
jump helpers, Air stop/stuck, Fireman, Autostrafe, both Block modes, Edgebug and
Auto edgebug, Bounce, Headsurf, Wall climb, Pixelsurf, Texture bug, Head bounce,
Seam view and Hints. Independent master toggles remain on the page. Sound widgets
inside these panels use their own gear. Features without secondary controls
retain their checkbox and ordinary right-click bind menu.

27.11-011: Inner glow adds `Fill colour` and `Fill opacity` directly after
Rim power, using existing ColorRow/Slider roles. The fill defaults to opaque
black; its alpha is multiplied by the material's master Opacity and the side
swatch alpha. Master opacity also scales the native Fresnel contribution.
No new tokens or motion values. Production controls passed 260/400 px widths
at 1280x720, 1920x1080 and 3440x1440: label fit, common keylines, independent
master/fill values and 0/1 drag endpoints. Narrow/wide captures inspected;
removed a literal `##inner` suffix exposed by ColorRow's text renderer.
ESP Glow retains separate color/alpha: scene Glow/Outline auxiliary passes
bypass chams. Native CS2 appearance is still a runtime verification.

27.11-010: captured preview layers are sampled only inside the menu renderer.
The nearly transparent Panorama host no longer composites a second weapon at
the screen's top-left. Scene rendering remains active for live previews and
sticker interaction. Production WARP verified outside/inside menu behavior,
nested scopes, unchanged captured pixels and unrelated UI texture passthrough.
Native CS2 compositing and editor interaction remain unverified.

27.11-009: enabled Remove bobbing reveals the inherited `Strength` percentage
slider, 0–100%, default 100. RCS reveals independent `X strength` (horizontal)
and `Y strength` (vertical) percentage sliders before its existing noise controls,
both default 100 and persisted per effective weapon group. RCS works without Aim.
No new geometry, font, palette or motion tokens. Production Widgets passed
click/drag independence, 0/100 endpoints, label fit and shared keylines at
260/400 px on 1280x720, 1920x1080 and 3440x1440; both captures were inspected.
Whole-card CS2 interaction remains unverified.

World material colour/opacity/replacement excludes item-preview composites,
UI, stickers and charms. Wireframe retains its existing controls but uses
pixel-width GPU edges; Inner glow uses immutable native Fresnel variants.
Their actual CS2 rendering remains a separate runtime check.

27.11 removals: Misc / GAME adds adjacent `Remove scope` and `Remove bobbing`
Feature checkboxes after Remove left arm. Both default off and inherit bind,
row spacing, typography, focus and press feedback from Widgets; no new values.
Scope only suppresses the optical overlay. Bobbing suppresses walking oscillation,
velocity drift and the airborne envelope; native history and authored clips remain.
Only unavailable/waiting native hooks add a Hint row. Config Save is explicit.
Target matrix remains 260/400 px cards on 1280x720, 1920x1080 and 3440x1440.
Whole-card in-game layout and effect verification remain pending.

26.11 crane entry sweep: Debug tools has one full-width 26 px Start/Stop button
after the existing HS demo lab, with inherited Widgets spacing and interaction.
A wrapped disclosure above it identifies native trajectory/failure recording,
the APPDATA records path and indefinite retention. Status below reports progress,
verified routes, completion or interruption. Recording is manual and off by default;
the same control cancels at the next native slice and keeps partial results.
Uses the existing scrollable native menu at its supported viewport sizes.
In-game rendering and geometry still require CS2 verification.

Skins / PLAYER MODEL adds `Legacy airborne legs` after Model changer.
Independent Feature checkbox, off by default, with the existing bind, spacing
and press feedback. It works with the original or selected agent. The same
toggle includes the approved 2025 airborne legs, original landing recovery and
takeoff/rebound transitions (27.11-016). Walking returns to native after the
100 ms impact window + 120 ms fade; standing plays the original recovery.
No new visual values; in-game whole-card verification pending.

Skins / WEAPON ANIMATIONS adds `COD grenade animations` immediately after
Instant inspect. Independent Feature checkbox, off by default, with the existing
bind, spacing, fonts and press feedback. Tooltip maps HE/M67, flashbang/M84 and
smoke/Smoke and identifies retained CS2 models. No new visual values.
Native whole-card layout and in-game animation playback require CS2 verification.
The enabled grenade row reveals Pull pin (CS2 / COD, including the held pose),
then independent LMB, LMB + RMB and RMB throw-source combos. Short button labels
fit the inherited 42% label column at the 260 px minimum card width.
Each throw directly selects CS2 / Frag / Flash; there is no shared throw-style row.
Use existing Widgets combo spacing, width and motion. Middle strength is retained
through release so the selected clip does not change when the buttons are released.

27.11-008 Legit: Weapon group precedes the GLOBAL controls. Each Silent checkbox
immediately follows its owner: Aimbot in GLOBAL, Trigger in TRIGGER. Both use the
effective weapon group, inherited Feature/bind geometry and feedback. No new tokens.
Manual fire uses Aim Silent; automatic fire uses Trigger Silent. Only Aim controls
camera steering. Whole-card/in-game checks remain separate from offline fixtures.
Production controls passed D3D11 WARP at 260/400 px on 1280x720, 1920x1080 and
3440x1440: label/value fit, equal combo pitch, independent three-way source
selection and independent Silent toggles. Narrow/wide captures were inspected.

World / Camera: enabling Shoulder camera reveals the existing shoulder swap action,
then Distance (30–200, default 92), Aim distance (20–200, default 58), FOV
(60–120°, default 90°) and Shot shake (0–2x, default 1x; zero disables it).
Use the existing aligned Widgets sliders and card spacing. Aim transitions ease
distance and reduce FOV by 8°. The projected player crosshair retains its colour,
outline and pixel geometry, follows weapon recoil and remains published between
view updates. Shot feedback is a short damped camera rotation with no input feedback.
An independent Camera sway checkbox follows the shoulder controls, before Motion
blur. It defaults off and supports the standard feature bind. Gameplay turns bank
the camera by at most 3° with a smooth return; it applies in first/third person
and shoulder view. Free/replay/kill cameras retain their own motion.
Knife hide-left-arm choices apply throughout deploy and repeated deploy animations;
the firearm deploy and reload exception retain their existing behaviour.

Configs / Share current cfg publishes a snapshot for the current match, with
Stop sharing in the same action slot. Tab shows `copy cfg` after the offering
player's name, using the native Panorama button and row height. Copying, copied
and retry are inline. Copied profiles appear in Configs without switching the
active config or autoload.

Player Model applies the selection without an equip action. Bare hands keeps the existing ten-tone selector; its material follows the
selection rather than the agent. No new controls.
Local stock agents with different equipment socket orders use a model variant
with the original slot order and the selected agent's attachment transforms.
Variants are built on first use under `game/csgo/cy862*/models` from verified
installed stock content. No model choice or weapon switch is synthesized.

Lobby previews keep the live player and weapon composition layers across frames.
Players never shows the SAS portrait or annotation-only stand-in. Agent rows in
Skins show the catalogue model in the standard tooltip instead of a downloaded image.
Player and catalogue previews use the stationary inventory-inspect pose and fixed
full-body camera, including on selection changes. Preview hosts fit their scene.
The agent stage uses the buy-menu scene's single character anchor and environment
light. If a requested preview has not arrived, its existing card or tooltip names
the waiting stage without writing a diagnostic file.

854: Menu/HUD geometry follows the presented backbuffer, not desktop resolution.
Map both Win32 pointer axes to the logical viewport independently; use the same
mapping for overlay hits and drop regions. Compact sticker layouts reserve 8 px
per outside edge while sharing the existing 1600×1000 ceiling and pinned Done row.

Desktop notifications: the square-cornered 378×101 slate card sits flush against
the monitor's top and left edges, not the taskbar work area. It never takes focus.
The 93 px body uses the menu's Segoe UI regular/bold (caption 14, title 16),
aligned at x88. An outlined event icon at (48,46) distinguishes startup stages,
ready, shader success/error/empty and sound preview. The 8 px progress strip
uses the live menu accent over its slate track. Enter by sliding down 220 ms,
exit up 160 ms, always opaque; clip to the destination monitor. No movement
when Windows animations are off. One result at a time for 3.5 s.
Settings uses the existing combo, volume slider and full-width preview button.

846: Name tag fields have a per-item quote checkbox. The ReShade list uses
one default-open disclosure, a full-width technique/file search and stable
active-first action. OnTop lives in the row context menu. The full-width clan
text field supplies the existing tag animation; empty uses `cycles`.

Skins / WEAPONS and KNIFE use the existing checkbox row for the selected item's
left arm. WEAPONS also has a shared reload exception. Stock T and CT knives have
separate choices; Bowie retains its bind.

Settings / MENU includes the native `Discord Rich Presence` checkbox in both builds.

Double-clicking any main-menu border restores both logical dimensions to the
initial 780×640 (limited by the viewport). The opposite border stays in place.

Head bounce: Movement / TEXTUREBUG appends an inherited Feature checkbox
with its bind popup, the existing missing-key hint, and a Status row.
Predicted contact and observed HB count are distinct. One instruction states
the hold-through-jump/current-posture requirement. Theme/Widgets retain all sizes,
keylines, colours and press/focus motion. No new visual values. Target matrix
is the existing 260/400 px cards at 1280x720, 1920x1080 and 3440x1440.
804-hb: build/config tests passed. The new row and runtime contact status
have not been visually or interactively checked in CS2. Public f_cycles
inherits the existing suppression of diagnostic Status rows.
Early-alignment update: the status now names wall alignment separately from
predicted contact and displays the measured side gap. Same wrapped Status/Hint
roles; live CS2 rendering remains unverified.

801: Settings / DEBUG adds an inherited 26 px full-width action for the
air strafe lab. An armed action can be cancelled before a moving air sample.
Inherited Status and Hint rows report the completed sweep, its baseline,
and any partial result. No new style tokens, file logging, game input, or
automatic setting changes. The game-native menu still needs visual verification.

752: A fixed header above the main scroll area shares its left edge with the
cards and has `Search features` aligned to the right. The results use the
existing field, card and selection roles; each row shows the feature and its
tab / page / card. Up/Down, Enter, Escape and click are supported. A result
opens its destination and scrolls to the row. The existing accent fills and
outlines the row for 2.5 seconds, with a quick entrance and eased fade; Windows
reduced-motion gets a static accent for the same duration. A currently hidden
row locates its card without changing settings. The window has the native
lower-right resize grip (logical minimum 640×484 when space allows). The
Settings / Menu `DPI scale` slider uses the existing percentage row, 75–200%,
default 100%. It scales the logical menu, input and ImGui overlays together;
game-native rendering and GPU effect buffers remain at physical resolution.
The scale applies on release or numeric commit, so the slider cannot move
under the pointer during a drag. On small screens the effective scale is
limited so the menu can still fit. The D3D11 WARP fixture passed search,
off-screen row navigation, resizing and scaled draw data across
1280×720, 1920×1080, and 3440×1440 (up to 150%).

Skins / Knife adds `Pattern scale` only for selected stock-knife paint. It uses
the existing slider (0.50–3.00×, default 1.50×); release or numeric commit
rebuilds the blade texture, without moving the seed's centre sample.
Chams / Dropped Weapons adds `Gold metallic` to the visible material list only.
It uses depth-tested metal reflections and a gentle four-second gold tint
shift, independent of the Visible swatch's hue. No new full-screen pass.
ESP: downward triangle rows are independently saved for enemies, teammates,
dropped weapons, chickens and the soccer ball. They start off, with white fill,
black outline at 85% alpha and 1 px thickness. The inherited slider sets
0–4 px; zero omits the outline, and both colours are editable. The 14×9 px
marker maintains 4 px clearance, avoids labels/icons, and is omitted rather
than clipped at the viewport edge. Player preview uses the same drawing path.
No changes to existing control styling or interaction.
WARP verified click/spacing, independent team state, outline pixels and
clipping at 260/400 px and 1280×720, 1920×1080, 3440×1440. The gold response
to the map's lighting and live marker placement remain unverified in CS2.

749: Shoulder aim consumes the non-optical RMB Attack2 press and release before
native input history without suppressing Attack1. Optical RMB stays native.
The projected reticle keeps the native fill and outline opacity while both
native alpha channels are muted; a brief trace dropout reprojects the recent
surface, otherwise the reticle uses the distant first-person ray. Early motion
blur excludes unwritten HDR samples before interpolating and uses the
viewmodel depth mask when available. No new controls.
The native input fixture retained repeated Attack1 press/release events under
held RMB and passed the next fresh optical press. WARP confirmed no darkening
at either edge of an HDR hole and verified fill/outline opacity restoration.
Live CS2 input, reticle and the native HDR colour target remain unverified.

748: Shoulder camera keeps the native reticle suppressed for the entire active
mode, not between individual frame callbacks. Holding RMB on a non-optical
weapon eases the camera closer and narrows FOV; the eye ray does not move.
Native optical zoom suspends gameplay third person until the player unscopes.
Motion blur can run on the linear world target before ViewModelForward.
Soccer ball / Through walls uses a late depth-tested silhouette built from
the confirmed ball's collision volume. Visible uses the native model; the
occluded finish approximates the selected material without changing its color.
D3D11 WARP verified world blur before a later sharp viewmodel pixel and
occluded-only ball pixels across a depth boundary. The reticle ownership
fixture verified no intervening writes while shoulder stays active. Native
stage selection, scope handoff and occluded ball placement in CS2 are unverified.

747: World / Camera adds an independent `Shoulder camera` row and an inherited
`Swap shoulder` action with a shortcut tag. The action shows the current side;
right is the session default. Swapping eases only the lateral camera offset.
The reticle uses the existing native-crosshair style and projects the first
surface hit by the first-person view ray. It does not move the aim input,
duplicate the centered reticle, or invent a hit if the ray misses.
Motion blur affects world pixels only; it skips frames without verified
viewmodel protection when the camera can show a viewmodel. The Viewmodel blur
slider is retired. Replay and ordinary Thirdperson use the scene transform
when available; Bone smooths local position and bone rotation.
D3D11 WARP verified toggle independence, side swap and shortcut capture/clear
at 260/400 px and 1280×720, 1920×1080 and 3440×1440. Pixel checks confirmed
zero changes to protected viewmodel pixels and left-only filtering on a
scoped unmodified native draw. The render-pose alignment, live trace and
game viewmodel-pass coverage remain to be checked in CS2.

746: Penetration crosshair / Crosshair gap matches the native line thickness,
outline mode and outline RGBA. Tick length and Edge gap remain independent.
`Native tint` changes only the native crosshair RGB: green for penetrable,
red for blocked, white for no result. The native shape and alpha are unchanged;
RGB ownership is released before drawing the injected menu.
Visuals / World / Camera has an independent, bindable `Thirdperson` row.
It uses the current view at the ordinary follow distance. Replay camera presets
stay separate. Replay target smoothing is bounded to local anchor motion;
the camera immediately follows the current body origin. Wall retraction is
immediate, and recovery uses the existing exponential camera idiom.
D3D11 WARP verified the actual menu rows at 260/400 px and 1280×720,
1920×1080 and 3440×1440: switching from Crosshair gap to Native tint hides
the size controls, and toggling Thirdperson does not toggle Replay camera.
Native HUD recolouring and camera/body alignment in CS2 are not yet verified.

Settings / DEBUG no longer exposes `Dump game modules` or its status line.
Adjacent controls retain their existing order, spacing, and interaction.

736: Legit / TRIGGER has a separate `Ball trigger` Feature row using the
existing bind popup and tooltip. It starts off with no key. A bound trigger
requires the crosshair on a visible ball and refuses shots that fail the spread
and occlusion checks. No new layout, palette, motion, or diagnostic file.

735: Visuals / Players and Visuals / Chams have a `MAP OBJECTS` card directly
under their existing preview. Each uses the inherited Target combo to select
Chicken or Soccer ball. ESP has Enable with colour, Box with stroke/outline
sliders, and Name with the standard scale control. Chams has independent
visible and through-walls toggles, colours, and materials; the player-only
fullscreen Shader is not an option. Both targets have separate saved settings.
The existing checkbox/swatch, slider, combo, and card roles are unchanged.
Production controls passed D3D11 WARP target switching, independent toggles,
label fit and row alignment at 260/400 px across 1280×720, 1920×1080 and
3440×1440. Live in-game ESP/chams for the ball remain unverified.

734: Penetration crosshair / Crosshair gap draws 2 px unoutlined ticks beyond
the native static crosshair and its outline, leaving the player's colours
intact. T style omits the top tick. Inherited sliders control Tick length
(4 px default) and Edge gap (6 px default); Circle / Square keep their own size.
The world square reprojects the latest nearby impact plane with the current
camera and sampled recoil offset instead of easing toward old aim positions.
Game-tick penetration results still own colour. No changes to menu styling.

Skins / KNIFE: `Default (yours)` shows the existing Skin, Wear, Seed and
Name tag controls. The Skin list for this model is limited to curated native
pattern finishes rather than weapon-specific artwork. Default restores the
original finish. The client test showed that the native paint kit changes the
selection but not the blade: stock T/CT materials lack `composite_inputs`,
and both meshes use one draw call for blade and handle. A blade-only mask
and material path are needed; whole-mesh recoloring is not a fallback.
Offline `stock_knife_mask` isolates CT's 2,000 and T's 400 blade triangles
from the installed meshes; neither has shared UV pixels with the handle at
1024x1024. The new first-person render path replaces only a verified original
stock albedo for a tagged draw, restoring its binding immediately afterwards.
Rust uses the native paint texture and palette but adapts wear and seed to the
stock UVs; it does not claim Valve compositor parity.

732: World / PARTICLES starts with adjacent `Model frost` and `Model wetness`
Feature rows above `Weather`. Both are visible and usable with any precipitation
type or with `Weather` off. Each uses the existing checkbox, bind, style and
motion; no new tokens. `weather_wetness` is persisted separately and defaults off.
The production ImGui rows passed WARP alignment, spacing and independent-click
checks at 260/400 px on 1280×720, 1920×1080 and 3440×1440. In-game effects
and whole-card appearance were not checked in this build.

728: DEBUG replaces the combined TB/HS recorder row with adjacent inherited
`TB record` and `HS record` Feature rows. Both are off unless explicitly enabled
or loaded from a config with the corresponding new key. The legacy shared key
does not turn either recorder on. No new styles, motion values, or runtime files
when the recorders are off.

726: HEADSURF adds one inherited `Widgets::Combo` row below Scan FOV:
`FOV mode` with `Fixed` and `Adaptive`. Fixed is the default; selection lasts
for the DLL session. Scan FOV stays editable and is the maximum for Adaptive
when flight has a defined direction. No changes to camera, near search or
hold controls. No new style, spacing, palette, or motion values.
WARP fixture checked label/value fit and switching without moving the slider
at 260/400 px across 1280×720, 1920×1080 and 3440×1440. Popup mouse
open/dismiss passed; inherited combo did not close on Escape with keyboard
navigation off. Whole-card CS2 layout remains unverified.

724: HEADSURF adds one existing `Widgets::Combo` row below Min planned hold:
`Entry height test` with `Any`, `Lower`, `Upper`. Inherit combo geometry, focus
and popup feedback; no new styling. The selection lasts for the current DLL
session (default Any) and filters proposed first head contacts, not observed
holds, feet surf or wall climb. No automatic recording or control upload.

Rare animations: the existing master reveals separate Deploy and Inspect
checkbox/percentage-slider pairs. Sliders retain their values when disabled.
The public build has no seed fields or search controls; actions without a
verified built-in seed are disabled there. Admin keeps seed entry and search.
The existing native checkbox and Widgets slider styling and feedback are unchanged.

710: Model frost is again a live independent checkbox. It controls local
model rendering and does not change the map or submit a console command.

Movement Hints: the client HUD reuses `hudinstructor`'s Panorama containers,
lesson snippet, classes and assets. Caption is one instruction; there is no
custom ImGui plate, fog layer, trail, or ring. World hints use Panorama's native
indicator arrow asset when the target leaves the screen. The snippet's default
arrow stays hidden so only the rotated bearing indicator is shown. The lesson stays inset and
shrinks from 100% to 50% as the view turns away; returning restores the exact
projected anchor and original size. Translation and scale use the same 25 ms
linear transition on the command clock (12 ms minimum interval). Only lesson
contents scale; the fullscreen positioning panel stays full size. A lesson lasts
14 seconds before the existing one-second fade, even if a movement completion
is recorded. The local game mixer plays the installed UI beep once per lesson.
Preview uses the static lesson container. No server entity or `sv_cheats` dependency.

709: World / Particles replaces the imitation frost checkbox with an explicit
local map reload action and a failure status. No action on config load.

Skins: each weapon/knife has an Animated texture selector with Off as the
default. A selected pattern exposes one RGBA colour row. Both use the existing
skin-editor controls and do not require a base material override.

Weather: Rain has independent density and ambience volume (default 8%);
Snow (windblown) has its own wind multiplier. Use the established Slider rows.

World / PARTICLES appends Snow (windblown) and Rain after the legacy modes.
Each exposes only its own layer checkboxes. Model frost is independent of
the precipitation selection. All rows inherit the existing Widgets roles.

695: Practice uses two Replay-style action buttons with independent shortcut
tags. The checkpoint belongs to this map/session; only shortcuts are saved.

689: Restore the pre-684 sticker editor's single preview scene and selection
behavior. Charm placement mode is scoped to placement, never panel creation.

686: Sticker and charm highlighting belongs to the preview material. Neither
input path paints a box or grip ring over the model. Keep the hand cursor.

685: Sticker editor prefers native surface dragging. Hover uses the hand cursor
and accent for the charm grip; the measured fallback outlines the sticker or
marks the projected charm grip once calibrated. No continuous calibration.

683: KNIFE uses independent contextual Hide left arm checkboxes for Bowie
and the default knife's Bowie animation set, with the existing Feature row.

681: Remove left arm retains its existing bind and position beside Remove legs.
The status reports a tagged scene draw, a recognized indexed DX11 draw, or
actual submission with left triangles removed. It does not report a bone edit
as evidence of a hidden hand. No automatic file capture.

677: Default T/CT model picks expose one two-option Variant combo in place
of paint controls. T varies finger coverage; CT varies the native material.
Uses the inherited label, sizing, spacing and combo interaction. Default
(yours), Bare hands and paintable glove models retain their separate roles.

676: WEAPONS uses a labelled full-width inspect-link field; a valid paste
selects the item and applies it. STICKERS & CHARM has a full-width 26 px
copy-group action and a labelled group-code field for the selected weapon.
Status uses the existing widget; invalid input keeps the current appearance.
Text/clipboard flow uses inherited font, spacing and input feedback.

672 supersedes the 668/669 Edge budget controls. The Edge card now uses the
existing Slider and Feature rows for flight-cone FOV, consecutive planned
contacts, direction, entry speed, deadstop rejection, one time budget and
crouch. Feet surf retains its independent bind. No new style tokens.
Min planned hold explicitly describes early flight routes only.

669 HS adds Base search time (7–35 ms, same persisted percentage budget) and
Min entry velocity (0–500 u/s, default 0) using inherited Slider geometry,
type, focus and press feedback. Extended time windows remain explicitly named.
No new style values; whole-card CS2 layout/interaction remains unverified.

668 surf visual debugger: separate Drawing Feature toggle, default off; inherits
Widgets press/focus and menu type/spacing. HS Search budget uses the existing
percentage Slider role, 100–500%, immediately before Hold safety. Memory-only
world timeline, maximum 4096 primitives/events; no simulation in Render.
Diagnostic motion is stationary world geometry held 8 seconds, then a linear
4-second alpha fade (12 seconds total), no flashing or spatial animation.
Search pose: frozen render-time skeleton translated to the exact search origin,
plus actual initial collision hull; if bones unavailable, hull remains.
Palette roles: search grey 180/180/180; face inherited yellow 255/220/60;
sampled trial orange 255/155/60; unselected candidate violet 190/140/255;
selected route inherited cyan 60/220/255; hold/validated section green 60/255/90;
cancel/budget/skipped search inherited recording red 255/95/80. All stages also
carry text and command number. Base alpha 230. Stroke 2 px over black 4 px.
Text inherits current ImGui font; black backing padding 4x2 px, radius 4 px,
world label offset 8 units above hull, viewport margin 12 px. Overlapping world
labels are omitted; eight newest events remain in the HUD at x24/y178, pitch
at least font height +6 px with heading y150, wrapping to viewport width minus
48 px. World starts retain their labels throughout lifetime.
Trial points sampled at 2 Hz per stage/feature, route display every four commands.
Candidate hulls never imply selected input; section caption gives only tested
commands, never guaranteed future duration. Config/disable/map exit clears memory.
Build/ABI/state checks are separate from live CS2 readability/pose/FPS validation.

666 arrival markers: HS/PS points are supplied only by the selected native-tested
command chain or observed holding. Geometric candidates are not catch markers.
The ring uses that chain's original horizon and remaining commands; cancelling
the route clears its marker. The filled disk still requires observed holding.
Existing colors, dimensions and projection remain the interface values.

665: removed the fixed-addon controls/catalog and rendering bridge; source and
assets retained separately at E:/_cheat/Archived-addons-20261117-664.
Arrival markers: geometric candidates remain hollow. Only a verified selected
solver plan can advance the ring; only observed holding fills the disk.
An expired ETA cannot promote a candidate to a successful catch.
TB preview is independent of mesh visualization and diagnostics.

659 MIGI recovery: Russian action labels and a concise Rust-owned status,
blocking reasons and next step replace the always-expanded converter transcript.
Full source path/report remains under the native Technical report disclosure;
Open reports and Retry stay available outside it. Blocked explicitly means not
enabled; a retry is described as useful after source/converter changes, not a fix
by itself. Model adaptation limitations and missing source textures are separate.
No new colours, fonts, spacing or motion tokens. Inherit Widgets press/focus
feedback and native TreeNode disclosure; 656 viewport/text matrix remains required.
Production WARP checks passed at 400/584 content widths, 1x/2x text and the three
656 viewports. Russian glyphs and blocked-state screenshot inspected at 800x700:
summary/actions fit, report collapsed, no custom style values or idle motion.
Audio ready/selected actions still pass the real Rust ABI fixture. In-game
picker, drag/drop and full keyboard/disclosure interaction remain unverified.

658 MIGI audio-only packages use Enable/Disable without a restart suffix.
Other resource classes retain the explicit restart labels. Rust publishes the
capability bit; the native UI does not infer it from filenames. Selected audio
rows show actual waiting/ready/failure status, with loading gated by native
resource attachment and binding readiness. Current voices retain their data and
finish naturally; disabling restores original routing for new requests.
Existing 656 geometry and 657 asynchronous controls apply.

657 MIGI package selection: ready packages expose one full-width inherited action,
`Enable on restart`; selected packages show `Disable on restart`, with Retry
disabled until deselection. Selection feedback explicitly requires restarting
CS2 because engine resources remain cached. No live-applied status is inferred.
Blocked packages expose neither enabling action nor a fictitious ready state.
Existing 656 geometry, text scaling and feedback roles apply.
Selection validation runs asynchronously: existing message area displays the
pending/result/error state; unrelated package operations are disabled until it
finishes. Ready/selected native WARP fixture passed the 656 geometry matrix;
selected 800x700 capture inspected. Tests cover the real Rust selection and
immutable resource ABI; CS2 behavior remains unverified.

656 MIGI manager: separate sidebar tab after Scripts. Inherit Theme typography,
palette, focus and Widgets press/hover transitions. Two equal 26 px picker actions
share the content width and ItemSpacing.x gap. Drop area is two native frame heights;
file/folder picker remains the keyboard alternative. Package rows and retry/open
actions use full-width 26 px buttons, with wrapped paths/results on the shared
left keyline. Existing outer content child scrolls for long names/results. No
decorative cards, palette, idle animation or fake percentage. Queue/running/blocked
states come from the Rust worker; incomplete conversion never exposes Enable.
Native WM_DROPFILES accepts only the visible drop rectangle; outside drops are
discarded. OS drag-over highlighting and live CS2 geometry remain unverified.
Target matrix: inherited 780x640 menu at 1280x720, 1920x1080, 3440x1440; production
control fixture also checks narrower 400 px content and 2x text. Picker actions
stack when their measured captions do not fit side by side; action height is at
least 26 px and grows with native frame height. Selected source/result text wraps.
WARP fixture passed 400/584 px widths, 1x/2x text and all three target viewports;
actual 800x700 fixture capture inspected. OS picker and Explorer drag/drop require
live CS2 checks; custom OLE drag-over feedback is not implemented.

631: The existing draw-list HUD drag regions (including spectator list) and
watermark publish their actual padded hit bounds to window-thread routing.
An overlay press keeps UI ownership until all held mouse buttons are released,
including outside its starting bounds; focus loss/menu closure resets ownership.
Camera gestures still start on empty space. Existing geometry, typography,
padding, snapping and motion are inherited unchanged. Production WndProc fixture
passes drag-outside/second-button/release/focus and stale-region cases; live CS2
drag and camera arbitration awaits confirmation.

625: `Custom ragdoll physics` shows one existing Widgets::Status line while
enabled: waiting for a new death, a concrete initialization failure, or live
custom body/sleep/physics-step counts. Memory-only; no file recording. This is
operational state, not a claim that native corpses are already being replaced.

624: Players / ESP adds independent `Radar hack` and `Custom ragdoll physics`
checkboxes after the side-specific ESP controls. Both default off and use the
existing Feature widget/bind/config semantics; neither depends on ESP being on.
No additional panels, helper prose, spacing or palette changes. Native UI
visibility and interaction still need CS2 verification.

619 pending: Hit point interpolates published world positions at the inherited
18/s exponential rate, independent of frame rate. New target generations,
expired targets and disabled binds reset interpolation; camera projection remains
current. Existing 606 sizes/palette/edge margins apply. A selected PS native trial
with an actual catch, or HS STOP accepted by final native replay, fills the ring
and its disk (existing 70/255 alpha role). Current holds also fill it; ETA-only
predictions remain below 100%. This indicates solver confirmation, not an
unconditional guarantee against future changed input/network/world state.
TB remains unconfirmed until an actual hold. Runtime motion remains unverified.

Pending corrective build: outside-menu camera gestures hide both the ImGui cursor
and the Win32 cursor (including WM_SETCURSOR); backend cursor selection uses None
during the gesture. Existing input and styling roles remain. Build passed;
live SDL/CS2 cursor visibility is unverified.

Pending 618: VIEWMODEL adds independent Camera FOV immediately after Custom
viewmodel's controls. Uses the existing Feature checkbox and Slider roles,
60–140 degrees, default 90, disabled by default. Config persists both values.
Optical scope zoom takes precedence; ADS interpolates from the chosen camera FOV.
26.11-010: Move time covers the full ADS entry even after idle. Animated exit
continues after RMB release, including camera FOV and shake fade; Instant still
returns immediately. Mouse sensitivity follows the animated ADS FOV using the
ratio of half-FOV tangents and returns to the user's base value on exit.
Native optical zoom retains its own mouse scaling. No additional controls.
No new visual tokens. Native in-game layout and camera behavior remain unverified.

617: Movement feedback controls live beside their own feature in its existing
card; jump variants share JUMPS. Each uses the existing Feature checkbox, Sound
combo and Volume slider with per-feature IDs. No new spacing, typography,
palette or animation tokens. Production controls passed toggle interaction for
all ten entries at narrow/wide fixture widths; the wide WARP render was inspected.
Menu closure preserves movement keys. A left/right press starting outside UI
capture temporarily returns relative mouse control to the camera until released;
the gesture does not issue attack buttons. Text/capture input remains exclusive.
Whole CS2 menu, SDL input and audible playback remain runtime checks.

616: Attack joins Draw / Inspect / Reload using the same action controls.
History has a second gradient swatch, 1–40 Copies, 1–30 ms Sample every and
independent visible/walls materials. Death pose keeps its own materials;
Death particles selects Solid/Glow/Ring sprites. Graffiti uses a native card
with catalogue loading state. Hit, kill and ten movement feedback entries
use existing sample combos and 0–100% volume sliders. ESP font selection is
isolated from HUD roles. Dual-mode preview places visible left, walls right,
with exponential boundary easing (rate 18/s); single mode fills the preview.
Existing Theme/Widgets geometry and styling apply. Four-action WARP fixture
passed; new History/graffiti/sound whole-card geometry and native split-preview
rendering have not been visually verified.

615: ESP drop targets follow the cursor and accept occupied docks; free dragging
preserves the grabbed point. Destination bars/flags use the target orientation.
Draw / Inspect / Reload now use the existing CheckCombo animation-source control;
unchecked inherits weapon/global selection. Trail count is labelled Copies.
Existing typography, spacing, colours and motion retained. Production WARP fixture
passed both-end bar dragging, occupied targets, cancellation, scaling and all three
action selectors. Fixture screenshot inspected; whole in-game menu remains unverified.

614: Skinchanger adds Instant inspect and per-weapon Draw / Inspect / Reload
source combos. Each action has inherited CheckCombo rows Own shake (Off/Addon)
and Own sounds (Original/Addon); unchecked inherits prior behaviour. Existing
Theme/Widgets spacing, keylines, typography and interaction feedback apply.
Native layout and CS2 behaviour are unverified. Sound overrides currently route
existing mapped samples only; they do not inject missing addon events.

610: DRAWING adds `Hit point` after `Headsurf walls`, using the existing
Feature checkbox, row spacing, bind popup and press feedback. Persisted as
`catch_hit_point` (default on), independently gates the shared PS/HS/TB
arrival circle; wall/seam drawing settings do not gate it. Geometry and
motion remain the 606 marker roles. In-game whole-card appearance unverified.

606: user-requested arrival marker size is 3× the 603 geometry, shared by PS/HS/TB:
centre radius 7.5 px / black backing 12 px; track/ETA radius 30 px;
stroke 6 px / black backing 12 px. Safe viewport margin 42 px.
All sizes derive from ArrivalMarker::SizeScale=3; ETA, opacity, palette and
48-segment rings retain their existing behavior. In-game appearance remains unverified.

600 final geometry amendment: minimum transcript is **2 line pitches** (supersedes the
3-line minimum below); composer stays 4 lines. This leaves actions reachable at 640×480
with outer scrolling for provider errors. No other geometry changes.

600: Scripts gains workspace-level Scripts / Chat native tabs; Chat is accessible with no selected script. Inherit Theme typography/palette, Widgets::Button 26 px press/hover feedback and native focus/tabs. Connection actions use three equal columns, Send/Stop and Check/Open draft two. All fields share the full content keyline. Chat has Conversation / Generated Lua views: transcript fills available height after reserving a 4-line composer, context toggles and actions; minimum transcript 3 line pitches, code preview 4. Outer child scrolls if error text or small dimensions need more height; long messages wrap, code scrolls. Viewport matrix matches 597. Pending/generating captions and retryable errors reflect actual worker state. Models list only confirmed zero-cost routes; quotas have an explicit provider scope/unavailable state. Import creates a fresh unsaved draft, then selects Scripts; no overwrite or auto-run. No upload surface: context comes from the existing editor/console. Native tab/selection feedback is inherited; no ambient motion or new colors. API/install/syntax and CS2 verification are tracked separately.

598: Lua text can select a script-owned TTF/OTF font (6–128 px) or the existing menu/esp/bold/hud font roles. Private script atlases do not add or replace fonts in the menu atlas. Text measurement and drawing use the same font/size; explicit release is deferred past the draw-data frame, and unload retires script resources. No menu palette, geometry, typography defaults or interaction motion changes. Custom type is content chosen by the script author, not a replacement product theme.

597: Scripts adds a native file/editor workspace. Inherit Theme fonts/palette, native inputs/tabs/selection and Widgets::Button press/hover feedback; no idle motion. File column starts at the existing 160 px sidebar role and is resizable. Editor fills remaining width; action grid uses three equal columns, existing 26 px buttons and native cell spacing. Source, Controls and Console are tabs. Filename stays labelled, dirty state is explicit, errors wrap, drafts survive file selection and deletion. Save preserves revisions; Delete moves files to scripts/на удаление and retains the draft. Main menu geometry remains inherited; the standalone workspace fixture targets 640×480, 800×600, 1280×720, 1920×1080 and 3440×1440. This flow has no upload surface: external editing uses Open folder. Runtime script execution is synchronous and does not show a fictitious loading state. Actual game UI and game-thread API behavior require CS2 verification.

596: Settings / MENU adds the inherited native boolean checkbox Diagnostic logs, default off, persisted as automatic_diagnostics. One hint identifies the automatic-log scope and distinction from explicit recordings. Sticker editor uses the main viewport work area each frame, centred, with inherited 86% width / 82% height bounds and a new preferred maximum 1600×1000 (prevents unbounded desktop-sized editors). Sidebar is 25% of available content clamped to 240–300 px; fonts/control heights are not shrunk. Selected names wrap. Catalogue fills remaining measured space after reserving the existing slider geometry (font height + 14 px track) and 24 px Reset/Remove controls with ItemSpacing.y. Minimum list is three text rows, with sidebar scrolling as fallback. The 28 px Done action is pinned outside the scrolling child; Escape still closes. Outer window has no scrolling; native child scrolling and inherited control press/hover motion remain. WARP fixture renders production sizing, slots, catalogue, values and close controls at 800×600, 1024×768, 1280×720, 1920×1080, 2560×1440 and 3440×1440, including live resolution changes, long names, empty/selected/charm/loading states. Done click/Escape and work-area bounds passed; Full HD/2K/sidebar and 800×600 screenshots inspected. Preview itself is a labelled offline fixture; actual fullscreen rendering and native picking remain to be checked in CS2.

595: HUD / Spectator list adds Hide enemy targets using the existing native ImGui boolean-checkbox role (as in skin overrides), default off, persisted in config. It hides only enemy target suffixes, not enemy names. Spectators are grouped under teammates then enemies; unknown/unassigned teams use spectators below, never falsely classified. Empty groups have no heading. Within each group, players watching the local player remain first and bright. Inherit HUD 18 px row / 14 px caption roles, 2 px caption gap, 1 px row gap, 10 px entry slide and 0.15 s fade/ease-out. Group separation is one caption height, scaled; headings fade/collapse with their rows. Existing drag anchor and shared alignment keylines cover all groups. No new palette/font or idle motion. Actual production controls/HUD rendered on WARP at 260/400 px; screenshots inspected. Checkbox clicks, grouping, target visibility, neutral/empty states and settled text/drag geometry at scales 0.5/1/3 on 960/1920/3440 px fixtures passed. CS2 entity/team behavior and game-world contrast remain unverified.

592: SkinEntry adds Key colors immediately after Skin, using the inherited full-content-width 26 px Widgets::Button. Its native popup takes the current card content width, inherited window padding/fonts/colour/focus/press states; four equal slot groups each have a labelled enable checkbox and full-width RGB editor. Defaults come from the schema; disabling one slot restores that default, Reset colors clears all, selecting another skin clears the previous palette. Empty/unavailable states identify missing skin/schema. No custom theme or motion tokens. Production WARP fixture exercises 260/400 px cards, popup geometry, equal row pitch/keylines, enabling, numeric colour dragging and reset; screenshots inspected. In-game material response still requires confirmation. A skin material may consume fewer than the four native palette slots.

591: Own animations and Own weapon/charm chams work independently of Addon animations and View model chams. General toggles apply defaults only to items/parts without overrides; with a general toggle off, untouched items retain original animations/materials. Per-item chams keep their own overlay. Existing controls/geometry/press feedback unchanged; weapon hint now states that View model chams may be off. No new style values or controls. Production selection/publication tests pass; actual game activation and restoration require runtime confirmation.

590: native decor acquisition uses the selected-object GPU hit at pointer-down, mapped from the aspect-fitted preview to native viewport pixels. This supersedes rectangle padding in the native path. A press stays pending until its own tagged readback arrives; movement cannot reclassify it as camera input. Hit latches dragging until release; miss starts camera from the original press. Missing readback after 750 ms cancels the gesture. Pending/retry text replaces the existing top-left hint; captured decor uses the existing hand cursor. No calibration movement/frozen preview in the native path. Canvas geometry, typography, colours and motion are inherited; no new controls. Middle pan, wheel zoom and right-button sticker rotation remain. Synthetic shape holes, stale responses, release outside and pixel mapping at 400/800/1600 pass offline; actual game coverage, timing and screenshots are unverified.

588: decor pick targets use screen-space roles: minimum 40×40 px, sticker bounds +12 px, charm bounds +16 px. Expanded margins retain the pointer-down offset (no centre snap). Native charm placement may deviate up to 12 screen px from the requested point; larger solver snaps restore the last accepted placement until the cursor reaches an allowed region. Calibration probes remain unconstrained. On release, persist the solver's accepted position and move cached hit bounds by actual movement. Inherit existing canvas geometry, fonts, colours and mouse cursor; no new controls or animations. Native helper/hook tests and build checks are recorded separately; in-game placement feel remains unverified.

586: focused editor-input correction, inherited native appearance and geometry. Unclassified LMB movement past ImGui's existing drag threshold cancels calibration/frozen preview and starts the camera; a cached hit retains decal dragging. Stationary first-click calibration remains possible. No hover/idle probing, new controls, style or motion values. Extracted input-state scenarios passed; actual CS2 interaction/frame timing remains unverified.

584: WORLD MATERIALS adds Sun disc as section 6 using the inherited Section combo and Colour checkbox/swatch, with no replacement controls. This names the visible solar disc separately from the existing Sun colour light control. Native WARP fixture checks all seven sections at 260/400 px; Sun disc screenshots inspected, no clipped labels or overlapping controls. No new style or motion values; in-game whole-card validation remains pending.

583: WORLD MATERIALS adds Clouds as the sixth item in the existing Section combo. Sky and Clouds expose only the existing Colour checkbox/swatch; the cloud swatch tooltip identifies the baked-texture limitation. IDs 0–4 and their config keys remain stable. No new style or motion values. Production controls rendered on WARP at 260/400 px; all six sections' toggles and sky/cloud row counts passed, both Clouds screenshots inspected without clipping/overlap. In-game whole-card rendering remains unverified.

581: Misc / GAME adds Auto throw on enemy immediately after Grenade trajectory, using the existing Feature checkbox/bind menu/row spacing/typography/press animation. Default off; independent of trajectory visibility. Tooltip explains direct contact with current enemy hitboxes rather than blast radius. No new style values or independent animation. Native fixture covers the two adjacent rows at 260/400 px; in-game operation requires validation.

Theme.cpp and Widgets.cpp supply inherited fonts, colours, spacing, card geometry and interaction animation. This addition introduces no independent palette or font.

ReShade is an existing World-page card. Buttons use the existing 26 px full-content-width action role used by adjacent feature cards. Feature toggles use Widgets::Checkbox and scalar controls use Widgets::Slider. Technique checkboxes and parameter trees inherit the ImGui style. Effects do not process the cycles menu.

States: disabled, compiling, ready, initialization failure and empty techniques. Details are in ReShade.log. Runtime UI was not visually inspected inside CS2.

The depth direction selector reuses Widgets::Combo beside the ReShade status. Depth status reports real dimensions/sample count/direction or the missing-depth state. AO/DOF controls reuse the existing generic parameter trees. No new interface colours, geometry or animation values are introduced. The 383-rs panel was confirmed working by the user; the additional depth selector was checked through compilation, not an in-game screenshot.

385-rs: the existing ReShade status block also shows shared hook readiness and capture counts. No new controls or style values; extra diagnostics are written to DepthCapture.log. In-game layout of these additional status lines is not visually verified.

386-rs: Protect game HUD and the MSAA depth / Depth smoothing selectors reuse existing checkbox/combo controls. Radius, Strength and Edge preservation use the existing sliders and only appear when smoothing is enabled. HUD status distinguishes effects-before-UI, compilation, and missing-stage waiting. No new style values are introduced. Compilation and GPU behavior were tested; the new controls still need in-game layout/appearance verification.

387-rs: the same ReShade card adds a full-width preset selector, explicit Save, a persistent New preset name label, and Save as new preset using the existing 26 px full-width button role. Unsaved state is a trailing star; native modal actions preserve/discard/cancel before switching or reloading. Technique checkboxes are drag sources/drop targets with inherited ImGui highlight and drag preview; their context menu provides Move up / Move down. Rows keep stable effect/name IDs. Parameter labels wrap above full-width controls so narrow cards and annotation ID markers do not hide labels. Categories, units and shader help text preserve the supplied metadata; no decorative narration or new palette/font/spacing values. Native ImGui controls inherit the current press/focus/drag states. WARP tests validate ordering, presets and metadata; in-game geometry and interactions are not yet visually verified.

388-rs: weapon and knife cards add the existing full-content-width ImGui text-input role with a persistent Name tag label, matching the skin editor's established spacing/font/colours. The knife's original model also exposes the field; gloves omit it. The empty-field consequence is supplied as a tooltip. Block-front help now describes a fixed map axis and perpendicular tracking. No new style values or animation roles. Compilation is checked; the native in-game field layout/nameplate appearance is not yet visually verified.

390: Players adds an ESP PREVIEW card in the existing right column, before Items & Grenades. It uses the existing Theme palette/fonts/card padding. The canvas is 310 px high, inherits the 8 px child rounding, and fits its entire layout inside a 12 px inset. A full-width Expand preview action opens a 560 x 650 resizable native modal. All annotations use the production EspOverlay renderer and distance-independent preview scale; Valve's native SAS inventory portrait preserves its aspect. This is a static inventory portrait, not a live 3D model. Box, glow colour guide and skeleton guide stay attached to the portrait.

Movable annotations: Name, Avatar, Health, Health bar, Armor bar, Armor, Money, Flags. Each has twelve docks (top/right/bottom/left, three alignments each). Text, icons and bars have a 3 px scaled gap; docked rows avoid overlap. The 34 px magnet radius and 4 px hit padding help acquire small elements. Free dragging follows the pointer; docking and settling use 1-exp(-18*dt), matching the existing HUD motion. The selected/hovered outline and target dots use Theme::Accent/TextFaint. No new palette or font. Drop outside cancels, Escape cancels, and release inside selects the nearest dock.

Persistent Element and Dock labels, enable/Show disabled toggles, Scale slider and Reset layout provide a non-drag alternative. The active Enemy/Teammate tab selects an independent layout. Layout changes remain unsaved until the ordinary config Save action. The real ImGui/DX11 editor was rendered on WARP and visually inspected at narrow and wider card widths; drag/drop, cancellation, large-scale fitting and dock geometry passed automated checks. In-game placement remains to be confirmed in CS2.

392: Visual font reuses Widgets::Combo with its existing popup, keyboard focus and search-field role. Windows families appear after the original presets with a Windows: prefix; the popup inherits existing widths, 320 px height limit, padding, colours and scroll behavior. Search handles Unicode case-insensitively. Unavailable selected families show the existing Hint error role and use original overlay fonts. Menu fonts remain unchanged. The actual ImGui/DX11 WARP popup was rendered and visually inspected; font selection/fallback behavior was tested. In-game verification remains pending.

393: Each of the five feature-tab headers has a right-aligned preset combo using the existing 58% field width. Its popup lists snapshots, then Create / Save / Rename / Delete; a native modal handles names and delete confirmation. The tooltip identifies the parent; a trailing star marks changed tab settings. Existing fonts, colours, popup geometry and native focus states are inherited. ESP direct dragging follows the grabbed point, with an independent dock outline; docking keeps the existing 18/s easing. Hit padding is now 8 px with direct-hit priority. Scrolling rebases the canvas without animated lag. Native WARP renders and regression tests were checked; CS2 in-game validation remains pending.

405: Weapon and knife cards reuse the existing checkbox, material combo and colour editor for a per-item first-person chams override. The existing View model chams switch remains the master; no new styling or motion. Config round-trip is checked; in-game appearance remains unverified.

427: Replay Record/Play are full-width 26 px command buttons with a shortcut tag (4 px gap, 12 px tag text padding), reusing Widgets::Button hover/press/highlight states. There is no mode popup or persisted running state. Active captions become Stop recording / Stop playback; the other operation and file actions are disabled while busy. Recording has a foreground REC mm:ss.s badge independently of Draw path: inherited visual HUD font, CardBg/Border/Text roles, 12/8 px inset roles, 8 px rounding and 20 px screen safe margin. Theme::Recording uses the existing speed-warning red (255,95,80); the REC label conveys state without colour. The badge is static apart from elapsed time; no flashing. The recorder card and native actions were rendered and tested on WARP at narrow/wide card widths; a 1280x720 recording-state render was inspected. Badge bounds passed at 960x720, 1920x1080 and 3440x1440. In-game validation remains pending.

428: Replay adds the existing Feature checkbox above the Record/Play actions, preserving inherited spacing, font and button roles. Disabled master disables both actions and overlays. The native scoreboard status cell contains a centred 16 px trust orb before the medal: 1 px translucent rim, 66% x 35% upper highlight, 62% x 20% lower reflection, existing trust palette and a pale lower gradient. No new column or independent animation. Recorder card was rendered on WARP and visually inspected; native scoreboard placement/style has JS contract coverage and still requires in-game validation.

## 03.11-430: material overlays

Overlay controls use existing Checkbox, color swatch, Combo and Slider widgets. New material controls preserve Theme spacing and typography. A D3D11 WARP fixture rendered the actual controls at 350 px card width; inspected without clipped labels or overlapping controls. Material appearance in game remains unverified.

## 03.11-431: world sections

World material controls inherit Widgets::Combo, Checkbox and colour swatches, with section-specific IDs. Sky omits material replacement; enabled replacement reveals a material combo. No new font, palette or spacing values. Native D3D11 WARP render at 350 px card width was inspected without clipping or overlap; actual CS2 map appearance remains unverified.

447: Pixelsurf adds Auto approach using the existing Feature checkbox and four existing slider rows: Search distance, Steering strength, Approach angle, Keep speed. Settings appear when enabled and inherit card width, spacing, typography, press states and binding popup. The hint identifies the shared Pixelsurf bind. No new style values or nested card. Native WARP fixture checks enabled/disabled states and narrow/wide widths; in-game behavior requires testing.

566: retired Neon settings removed; Glass retains its existing sliders, colour row, IDs, geometry and motion. No new UI values or redesign. Neon already returned GlassType=0 and was absent from material lists, so the active Glass editor layout is unchanged. Static reference/legacy-config/material tombstone tests and compilation are checked; no new in-game screenshot was captured.

574: Pixelsurf adds Search budget directly after Predict ticks with the inherited Widgets::Slider label/value/track layout, fonts, colours, spacing and hover/drag feedback. Range 100–300%, default 100%; Ctrl+click numeric entry is clamped to that range. One inherited Hint explains the CPU/FPS consequence. The preceding prediction hint no longer describes its unscaled time limit as an absolute maximum. No new style values. Production control rows were rendered on D3D11 WARP at 260/400 px card widths: shared keylines, label/value separation, click/drag endpoints and range clamp checked, both screenshots visually inspected without clipped/overlapping text. Whole in-game card geometry and FPS effects are not verified by the fixture.

578: Misc / GAME adds Grenade trajectory with the existing Feature checkbox, bind menu and colour swatch; default off. Inherit row geometry, font, press/hover motion and the existing grenade-smoke default colour. Tooltip explains approximate physics rather than repeating the label. World overlay roles: trajectory stroke 2 px, bounce ring radius 3 px/stroke 1.5 px/12 segments, endpoint ring radius 6 px/stroke 2 px/20 segments; unfinished-tail cross half-size 4 px/stroke 2 px. Endpoint and capped tail differ by shape, not colour. No idle animation; near-plane-clipped segments follow the sampled aim. Native WARP control fixture passed on/off and label fit at 260/400 px; both screenshots visually inspected, no clipped label or swatch. In-game collision accuracy, contrast and whole-card geometry require CS2 validation.

603: PS/HS/TB world arrival marker: 2.5 px centre dot with 4 px black backing; concentric 10 px radius track and clockwise ETA arc, 2 px stroke over 4 px black backing, 48 segments. Inherits existing catch cyan and held green. Only a confirmed current hold fills the complete ring; predicted arrival is capped at 98%. No labels, spinning or decorative pulse. Updated remaining time controls progress; interpolation is limited to one simulation tick, with stale targets removed at 150 ms and a final 50 ms opacity fade. A new target/height, expired prediction or renewed approach resets its horizon. Releasing the bind or disabling its visualization hides it immediately. The whole marker is omitted within 14 px of the viewport edge or behind the camera. Uses catch_draw for PS/HS and tb_visualise for TB. No additional traces/simulations in Render. No separate reduced-motion setting exists here: the only motion conveys ETA, and the point stays fixed in world space. Production publication/render code passed deterministic state and actual ImGui mesh tests at 640x480, 1920x1080 and 3440x1440. Initial/half/held mesh raster inspected in artifacts/hs603/markers.png: concentric, spaced, no clipped geometry. This fixture uses a mocked projection, not an in-game screenshot; world placement/contrast and native catch timing remain to be checked.
