# Sthira appearance themes

**Proposed design for owner review. The interactive preview is a disposable mockup; this document does not claim product implementation or native acceptance.**

The owner wants Alpha Planner inspired palettes and subtle mountain/plant variations to make Sthira feel fresh and polished. Preserve Sthira's calm editorial composition, the single rich editor, navigation, authorship and evidence. Owner vaults and unrelated changes stay untouched; implementation and verification use isolated QA.

## Approach and scope

Use two independent preferences: **Palette** and **Appearance**. This is the proposed engineering choice, based on Alpha Planner HY4's existing palette/brightness separation. The owner has approved a visual preview, not this implementation design.

| Approach | Trade-off |
| --- | --- |
| Independent palette plus Light/Dark/System | Retains current appearance behavior and makes every palette usable in either brightness. Recommended. |
| One flat list combining Light, Dark and colored themes | Short initial list, but loses independent System behavior and makes colored dark variants unclear. |
| Adopt Alpha Planner's entire visual system | Faster copying, but changes Sthira typography, density and identity beyond the request. |

Offer palettes **Sthira**, **White**, **Sky**, **Meadow**, **Paper**, **Sakura**, and **Light brown**. Appearance remains **Light**, **Dark**, **System**. Sthira retains the existing Warm Stone/Sage light and Obsidian/Sage dark looks and remains the default. The requested normal Light and Dark are represented by Sthira plus Appearance. All seven palettes have light and dark variants.

Settings → Appearance gains a labelled palette grid with small swatches and a separate three-way appearance selector. Selected controls expose their state to assistive technology; normal Tab/Space/Enter operation remains available. Keep the existing compact appearance toggle focused on brightness. Palette selection applies immediately without navigating, dispatching work or remounting the editor.

The preview's top controls are review tools, not proposed main-app navigation. Synthetic project/page text is clearly marked and must never seed a real vault.

## Palette direction

| Palette | Light direction | Dark direction | Decorative direction |
| --- | --- | --- | --- |
| Sthira | Existing warm stone and sage | Existing obsidian and sage | Existing watercolor mountains and olive sprig |
| White | Clean neutral canvas, charcoal controls | Neutral charcoal, soft silver text | Open pale ridges, sparse stems |
| Sky | Cool near-white, blue accent | Blue slate, pale blue accent | Layered misty peaks, fine reeds |
| Meadow | Pale botanical green, forest accent | Deep forest, soft green accent | Low rolling hills, rounded leaves |
| Paper | Cream parchment, ochre/brown accent | Warm sepia, amber accent | Soft terraced ridges, dry grasses |
| Sakura | Pale blush, restrained berry accent | Plum charcoal, soft pink accent | Gentle curved hills, small blossom sprig |
| Light brown | Almond/taupe, walnut accent | Dark walnut, warm tan accent | Rounded clay ridges, small dry leaves |

White, Sky, Meadow, Paper and Sakura start from inspected Alpha Planner HY4 tokens, adapted to Sthira's semantic roles and contrast requirements. Light brown is an original proposed palette; HY4 has no such theme. Preserve Sthira's current font stacks, type hierarchy, spacing and geometry. Do not copy Nevermind proprietary artwork, code or bundled fonts.

Exact theme values are captured in the isolated preview and may be adjusted for contrast during implementation. The builder may tune individual tokens within these directions. A materially different palette or layout returns to the owner for review.

## Artwork

Use original, bundled transparent watercolor illustrations. The preview uses existing Sthira watercolor plus authored SVG silhouette studies; those studies demonstrate shape direction and are not final watercolor assets. After design approval, prepare original raster variants in the same natural, soft style and review them in rendered Sthira surfaces.

Mountain/plant choices are decorative and paired with the selected palette. Keep existing Sthira artwork for its default palette. Keep the canonical application/Dock sprout unchanged. No new animation or independently configurable illustration catalogue in this increment.

Art occupies spare header/card/rail areas, never behind text or controls. Maintain opaque document surfaces. It must shrink or disappear before content becomes constrained, respect forced colors, and avoid adding a separate tree in editor gutters. No network-loaded images or fonts.

## Preference and rendering contract

- Keep `sthira_theme` and its accepted `light`, `dark`, `system` values. Add a separately validated palette preference, proposed key `sthira_palette`; missing/unknown values resolve to Sthira without rewriting owner storage during initialization.
- Keep `resolvedTheme` binary for existing callers. Apply a separate palette attribute to the root and semantic CSS variables for all surface, text, border, action, focus, art and wash roles.
- Share the same resolution rules between prepaint initialization and React. Stored System with a dark OS must paint the correct palette before React mounts. React subscribes to OS changes only as needed; storage unavailability leaves appearance usable in memory.
- Scope persistence as the existing desktop appearance preference does. No database/vault migration, template change, model selection, source change or workflow enablement accompanies a theme change.
- Convert affected visible hardcoded stone/hex styles to semantic roles, including scrollbar/grid, menus, dialogs, settings, graph, editor auxiliaries and buttons. Preserve the meaning and legibility of provenance, warning, error and status colors.
- Palette or mode changes preserve editor contents, Home drafts, form inputs, selection/caret and undo. Keep component identities stable; change styles rather than recreate editors or workflows.

## Verification and acceptance

Use temporary synthetic storage and an isolated app identity/webview profile as well as a QA vault. A separate SQLite path alone does not isolate appearance preferences. Do not launch an unisolated build or modify the owner's installed app, settings or vaults.

| Layer | Required checks before claiming that layer passes |
| --- | --- |
| Deterministic UI checks | Palette/mode validation, old preference compatibility, System resolution/listener behavior, prepaint agreement, unavailable storage, theme changes without lost drafts/selection/undo; semantic token coverage. |
| Browser preview | Fresh rendered comparison of all 14 resolved looks; Home, project overview, editor, directories, Settings, search and Agent review surfaces. Verify focus, hover, disabled/error states, art bounds and no horizontal overflow at normal and constrained windows, including 125% scale. |
| Accessibility | Text and controls meet their applicable contrast requirements; visible focus and keyboard selection; forced-colors content remains usable; decorative assets are ignored by assistive technology. |
| Native isolated GUI | Light/Dark/System startup and OS changes, persistence/reopen, constrained layout, 125% scaling, VoiceOver labels/focus and editor/selection preservation on macOS. Browser checks do not establish these outcomes. |

Run the repo's relevant automated checks and release gates for actual product changes. Keep generated screenshots/logs in a unique ignored QA directory. Record any concrete unverified acceptance in `docs/known-limitations.md`; update the permanent design policy only after the owner approves the expanded palette decision.

## Non-goals and remaining choices

No workflow packs, schedules, speech changes, model/tool behavior, global content reorganization, public-beta scope expansion, icon rebrand, user CSS editor, theme marketplace or remote asset service. Implementation does not certify packaging or public release.

The owner reviews the palette directions and illustration silhouettes in the preview. Final watercolor variants require rendered review after they are prepared. Exact internal token names, image compression and test organization are builder decisions within the approved contract.

Source references: [Alpha Planner palette definitions](/Volumes/Aman%20Ext/Projects/AlphaPlanner/alphaplanner-hy4/ui/js/themes.js), [Alpha Planner tokens](/Volumes/Aman%20Ext/Projects/AlphaPlanner/alphaplanner-hy4/ui/css/tokens.css), Sthira's permanent design/product/verification policies and approved `docs/design/references/` images. Those source references establish intended design, not current-build verification.
