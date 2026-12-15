# Ambient artwork

The bundled artwork follows `docs/design/references/home.png`. It is decorative, local, and independent of vault content. The original concept image supplied style guidance; no UI or example text was copied into these assets.

- `landscape-watercolor.webp`: sage/stone watercolor mountain panorama, used in headers and the Connections rail. Project cards use an ochre color filter.
- `olive-watercolor.webp`: five-leaf watercolor olive twig, used on project cards and in Settings navigation.
- `paper-grain.svg`: small, static, repeating paper grain.
- `terrain-contours.svg`: locally authored decorative contour lines, faded into the workspace corners. These are abstract terrain shapes, not geographical data. The companion sage/clay washes are CSS gradients with semantic theme tokens; document sheets and data surfaces remain opaque.

The original mountain and olive raster assets were created with the built-in imagegen tool with transparent backgrounds, then encoded as WebP at quality 92 while preserving alpha. Runtime CSS blends the pigment into warm paper in light mode and uses a separately tuned filter and screen blend in dark mode. Artwork is noninteractive, yields on constrained windows, and follows rather than overlaps reference content.

## Generation prompts

### Landscape

Create a production UI background artwork asset. Use the attached Sthira concept screenshot ONLY as the style reference for its softly painted mountains in the top-right header; do not reproduce any UI, text, panels or screenshots. A wide panoramic arrangement of 4 irregular natural mountain ridgelines, overlapping atmospheric hills in muted olive sage, soft grey-green, warm pale stone. Authentic delicate watercolor on cold-press paper, granulated pigment, dry-brush broken edges, variations in pigment pooling, organic detailed silhouette, not smooth sinusoidal waves or rounded cartoon hills. Sparse mountains across the bottom two thirds; top third and all four outer edges fade gradually into true transparency, especially bottom and left. Distant pale beige hills behind a more defined sage green ridge. Quiet luminous painterly look, subtle but visible green pigment, plenty of airy negative space. Wide landscape composition about 3:1. No sky block or white rectangle, no frame, no sun, no trees, no typography, no lettering, no icons. Transparent background.

### Olive twig

Create a production UI illustration asset. Use the attached Sthira concept screenshot ONLY as style inspiration for the small olive leaves on its first project card; do not reproduce UI, screenshot, text, cards or mountains. One elegant slender olive twig rising diagonally from lower left to upper right, with five narrow graceful pointed leaves, muted sage and olive grey greens. Authentic delicate watercolor botanical study: textured granulated pigment, uneven transparent color, delicate darker central veins and thin stems, softly broken dry-brush edges. Loose luminous natural brushwork, understated elegant warm editorial aesthetic. Large enough to see the painterly texture. Twig and leaves entirely within the canvas with generous transparent margins. No pot, no flowers, no lettering, no label, no shadows, no background wash. Genuine transparent background.

## Palette watercolor siblings

The owner approved original palette variations that keep the established mature watercolor style. **Default** retains `landscape-watercolor.webp` and `olive-watercolor.webp` unchanged. The twelve additional cutouts were generated with the built-in imagegen tool, using the original landscape or olive image as the corresponding style reference and requesting a transparent background. They are local WebP assets, independent of vault content; they do not replace the canonical application/Dock mark.

The shared prompts below plus each direction reconstruct the generation text. The referenced image is `landscape-watercolor.webp` for mountains and `olive-watercolor.webp` for plants. Shape studies from the disposable preview are not production artwork. Asset generation and these provenance notes do not establish rendered or native acceptance.

| Palette | Landscape asset | Botanical asset |
| --- | --- | --- |
| White | [landscape-white-watercolor.webp](landscape-white-watercolor.webp) | [botanical-white-watercolor.webp](botanical-white-watercolor.webp) |
| Sky | [landscape-sky-watercolor.webp](landscape-sky-watercolor.webp) | [botanical-sky-watercolor.webp](botanical-sky-watercolor.webp) |
| Meadow | [landscape-meadow-watercolor.webp](landscape-meadow-watercolor.webp) | [botanical-meadow-watercolor.webp](botanical-meadow-watercolor.webp) |
| Paper | [landscape-paper-watercolor.webp](landscape-paper-watercolor.webp) | [botanical-paper-watercolor.webp](botanical-paper-watercolor.webp) |
| Sakura | [landscape-sakura-watercolor.webp](landscape-sakura-watercolor.webp) | [botanical-sakura-watercolor.webp](botanical-sakura-watercolor.webp) |
| Light brown | [landscape-light-brown-watercolor.webp](landscape-light-brown-watercolor.webp) | [botanical-light-brown-watercolor.webp](botanical-light-brown-watercolor.webp) |

### Shared mountain prompt

Use case: style-transfer. Asset type: small decorative mountain illustration for a mature, polished local-first writing/research app, NOT a UI mockup. Input image is the existing approved Sthira mountain artwork; preserve its refined hand-painted watercolor medium, delicate translucent pigment granulation, atmospheric washed edges, restrained detail and wide low composition. Make a sibling variation, changing only the natural ridge silhouette and restrained color family to {direction}. Keep broad empty transparent space around the ridges, a soft misty fade toward the bottom, no hard rectangular backing, no cast shadow, no scenery objects, no lettering, no logos, no photorealism, no vector or cartoon styling. The art must read as the same artist and asset collection as the reference and remain quiet at about320px wide in a spare header corner. Genuine transparent background with soft alpha edges. Do not reproduce a checkerboard, paper rectangle or solid background.

### Shared botanical prompt

Use case: style-transfer. Asset type: decorative small botanical watercolor cutout for a mature polished writing app. Input image is the existing approved Sthira olive sprig artwork. Create an original sibling variation: {direction}. Preserve the same accomplished hand-painted watercolor style, fine natural branch detail, transparent pigment granulation, organic soft edges, asymmetry, lightness and restrained mood as the reference. Keep a single airy sprig, angled from lower-left toward upper-right and tightly framed to use the canvas naturally, with generous breathing room around it. Match the original collection; elegant botanical specimen, not a decorative sticker or vector icon. Genuine transparent background with soft alpha edges. No paper rectangle, no solid background or checkerboard, no shadow, no pot, no landscape, no frame, no text, no logo, no cartoon, no saturated colors. Must read softly and clearly at130pxwide.

### Palette directions

Insert the direction verbatim for `{direction}` in its corresponding shared prompt.

| Palette | Mountain direction | Botanical direction |
| --- | --- | --- |
| White | gentle, open, pale neutral misty ridges with generous breaks and soft low peaks; muted grey-sage, ivory and stone | a very sparse graceful botanical sprig with a few slender grey-sage leaves and fine seed stems; pale neutral grey-green and stone |
| Sky | layered alpine mountain ridges with slightly higher natural peaks and mist; muted slate blue, grey-sage and ivory; no bright blue | a graceful sprig of fine reeds with a few long narrow leaves; muted grey-sage and blue-grey, no vivid blue |
| Meadow | low rounded rolling hills in three overlapping layers; muted botanical sage and olive greens with ivory mist | a single gently curving botanical branch with small rounded fern-like leaves, quiet botanical sage and olive greens |
| Paper | weathered terraced mountain ridges, quiet horizontal strata; muted parchment, ochre, warm grey and sage | a restrained diagonal twig of fine dry grasses and small seed heads; muted sage, parchment and soft ochre |
| Sakura | gentle curved layered hills with one understated central mountain; very soft dusty blush, mauve-grey, sage and ivory; no saturated pink | a graceful thin diagonal twig with just three or four small delicate five-petal blossoms and a few tiny leaves; subdued dusty blush, grey-green and muted brown, no vivid pink |
| Light brown | broad rounded sandstone and clay ridges with soft terraced silhouettes; muted almond, taupe, warm ochre and grey-green | a graceful diagonal olive-like twig with slightly smaller narrow dry leaves; muted almond, taupe, ochre and grey-green |
