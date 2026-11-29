# Sthira design sources

Use the permanent [design and interaction policy](../policies/design.md) together with the [detailed design system](sthira-design-system-v1.md). Product behavior follows the [product contract](../policies/product.md). Fresh checks follow the [verification policy](../policies/verification.md).

Approved composition references:

| Surface | Target |
|---|---|
| Shell and Home | [home.png](references/home.png) |
| Document workspace | [document-workspace.png](references/document-workspace.png) |
| All Files and collections | [all-files.png](references/all-files.png) |
| Knowledge Graph | [knowledge-graph.png](references/knowledge-graph.png) |
| Settings | [settings.png](references/settings.png) |

These images are stable design targets, not evidence of a running build. Follow current policy where they show illustrative data or obsolete controls. Project overview and Connections follow [their](project-overview.md) [contracts](workspace-connections.md) and the shared system. Canvas and Explore & Plan have no separate approved image.

The runtime token source is `crates/sthira-desktop/ui/src/styles/sthira-theme-tokens.css`. The [design token sheet](sthira-theme-tokens.css) is supporting reference material. Keep generated screenshots/logs/reports in ignored temporary output rather than recreating audit albums here.

## Application identity

`crates/sthira-desktop/icons/sthira.svg` is the canonical application mark: the existing Lucide sprout on a rounded forest-sage tile. Its attribution is retained in `icons/LICENSE-lucide.txt`. Use the bundled mark offline; do not substitute an unrelated generic icon.

From `crates/sthira-desktop`, regenerate with `cargo tauri icon icons/sthira.svg --output /tmp/sthira-icons`. Copy only `32x32.png`, `128x128.png`, `128x128@2x.png`, `icon.png`, `icon.ico` and `icon.icns` into `icons/`. Generated mobile assets are not part of the desktop repository. Inspect the small raster and transparent corners after regeneration.

Keep `128x128.png` first in the Tauri icon lists: it is the native Unix window icon. A 512px first image did not expose `_NET_WM_ICON` in the tested Linux GTK desktop; the 128px image did. Keep the larger image in the package for launchers and scaling. The Linux desktop template names Sthira and matches `Icon` and `StartupWMClass` to `sthira-desktop`. An enclosing Xephyr window has its own icon; inspect the application's entry inside that desktop. macOS Dock appearance requires native Mac verification.
