# Godot 4.7.2 material maps

Use single-level RGBA8 PNGs with [opaque mesh materials](godot_mesh.md#materials).
The graphics code is idiomatic Honk that matches Honk's specs.
Scene loading uses `tscn::Resources`. The [Honk shaders](../../ports/godot/mesh_shaders.honk)
get the projection through `gpu::Uniform` and material data through
`gpu::ReadStorage` as in [§5.6](../design/05.6-targets-and-shaders.md).

## StandardMaterial3D

| Texture | Channel selector | Effect |
|---|---|---|
| `roughness_texture` | `roughness_texture_channel` | Multiplies `roughness` before the screen-space limiter |
| `metallic_texture` | `metallic_texture_channel` | Multiplies `metallic`, which defaults to zero |
| `ao_texture` | `ao_texture_channel` | With `ao_enabled`, attenuates direct light according to `ao_light_affect` |

Channels 0 through 4 select red (default), green, blue, alpha and the
RGB average. Samples use linear values, so a red byte of 128 gives
128/255 before rounding. Missing maps and `null` sample white.
Direct light occlusion ranges from zero (default, no effect) to one
(full texture weight). It affects diffuse and specular light, leaving
emission intact. Unshaded surfaces ignore all three maps.

Maps follow the albedo filter, repeat and UV1 settings. Set `ao_on_uv2`
to use secondary coordinates for occlusion. As for [emission](godot_lighting.md#shading),
`detail_uv_layer = 1` enables the shared UV2 scale and offset.

## ORMMaterial3D

Set `orm_texture` to use red for occlusion, green for roughness and
blue for metallic. These channels use UV1 even with `ao_on_uv2`.
Enable occlusion and set its direct light weight as above. The packed
material takes roughness and metallic directly from the texture and
uses a specular strength of 0.5. Without a texture, roughness and
metallic are both one.

## Tangent-space normals

On either material set `normal_enabled = true` and assign a PNG to
`normal_texture`. It uses UV1, the shared filter and repeat settings.
The [Honk shader](../../ports/godot/mesh_normals.honk) expands linear
red and green to signed X and Y and reconstructs positive Z, ignoring
blue and alpha. It blends the interpolated normal toward the mapped
direction by `normal_scale` (default one, supported range −16 to 16)
before normalizing. When enabled with no texture or with `null`,
the default red and green are 128/255, so large scales can still
tilt the normal. Unshaded surfaces ignore the map.

For a base normal map, the GeForce profile rounds the difference
between mapped and geometric normals to binary16 before scaling it.
Iris Xe retains the difference until after blending. This can change
the sign of the light cosine at grazing angles. Detail alone has
constant unit depth on both. See the
[rear-light comparisons](godot_diffuse.md#rear-light-and-normal-depth).

The vertex shader transforms the tangent, signed binormal and normal
individually. A back face reverses the geometric normal and preserves
the tangent and binormal. For the roughness limiter,
[interpolation planes](../../ports/godot/mesh_gradients.honk) reconstruct
the frame and UV of the adjacent pixel along each axis. This takes
nine storage rows and three extra vertices per nondegenerate triangle
when a light is paired and roughness is below one or has a texture.

## Detail layers

On either material, set `detail_enabled = true`. The
[detail shader](../../ports/godot/mesh_detail.honk) blends a second
color and tangent-space normal into the surface before lighting.

* `detail_albedo` supplies sRGB color and linear alpha.
  `detail_blend_mode` selects mix (0), add (1), subtract (2) or
  multiply (3). Alpha blends the base toward that result. Subtraction
  can give negative values before lighting, including on metals.
* `detail_normal` supplies linear red and green. The same alpha blends
  the encoded normal channels in all four modes. Without a base normal
  map enabled, blending starts at (0.5, 0.5) and uses unit depth.
* `detail_mask` uses linear red to blend the original color and normal
  toward those two results. Zero preserves the base. One applies the
  full layer. The mask always uses UV1. Set `detail_uv_layer = 1` to
  sample detail color and normal on transformed UV2 instead of UV1.

Missing textures and `null` give white for color and mask, and
128/255 in each normal channel. Unshaded surfaces use the color
blend alone. Detail alpha leaves opaque coverage unchanged.

## Honk

Set `MeshInstance3D.maps` to a [spatial::MaterialMaps](../../ports/godot/node_3d.honk).
Each of `roughness`, `metallic` and `ao` takes a `spatial::ChannelMap`
with a scene texture ID (`-1` for absent) and a `spatial::TextureChannel`.
Assigning an occlusion texture enables it. Set `ao_light_affect` and
`ao_on_uv2` on the maps and the shared UV2 transform on `emission_map`.
For packed input use the same ID with channels `Green`, `Blue` and `Red`
respectively and set both material multipliers to one.
Set `normal_texture` to a scene texture ID to enable normal mapping
and `normal_scale` to control its strength. For the default normal
texture, leave the ID at −1 and set `normal_enabled`.
For detail set `maps.detail` to a `spatial::DetailMap` with `enabled`
set to true, a `spatial::DetailBlend` and texture IDs for `albedo`,
`normal` and `mask`. Set `emission_map.detail_uv2` for secondary UVs.

The [batch](../../ports/godot/mesh_textures.honk) stores one linear
copy per texture ID. Using the same PNG as albedo, detail color or emission also
requires a decoded color copy. Both count toward the 128 MiB storage limit.
Indirect lighting, triplanar mapping and mipmap generation are unsupported.

## Comparison

The [mesh comparison](godot_mesh.md#comparison) includes 121
[map scenes](../../ports/godot/map_cases.py). On each GPU, 117 matched
exactly, including the packed and separate diffuse pairs, all channel
selectors, external materials and UV2 transforms. Four specular scenes
differed by one grayscale code at 64 pixels on Iris Xe and 92 pixels
on GeForce in total. Alpha matched throughout. These measurements apply
to the comparison scenes only.

Of 106 [normal and roughness scenes](../../ports/godot/normal_cases.py),
94 matched exactly on Iris Xe and 101 on GeForce, including both tangent signs on
ordinary and compressed meshes, the default texture at scale 16 and
the shifted normal and roughness pair. On Iris Xe 216 pixels differed
by one code, 202 in grayscale and 14 in red on an emissive grid.
On GeForce 22 pixels differed by one code and a single point-lit
pixel differed by two (40 versus 38). The comparison caps differences
per scene and requires matching alpha and coverage. Interpolation,
half-precision lighting and the roughness limiter can give larger
differences on other inputs.

When the light and view graze a surface, the half-precision GGX
visibility reciprocal can overflow on Iris Xe. Even a positive light
cosine can yield black despite emission if the numerator rounds to
zero. All 46 grazing comparisons matched exactly on both GPUs.
For the fixed normal at roughness 0.0715 the upper half of the quad
goes black on Iris Xe. At 0.0716 it stays lit. GeForce keeps both lit.
For nearly opposite view and light directions, small changes to the
half vector can still switch a highlight between black and white
outside these cases.

Godot applies `light_specular` after evaluating the material's specular
term. On Iris Xe the overflow can therefore turn a pixel black even
when this light strength is zero. Setting `specular_mode = 2` on the
material skips GGX entirely. The comparisons cover this distinction for
directional, omni and spot lights.

The roughness pair and a sphere without a normal map exercise the
limiter with scalar roughness left at one.

Of 105 [detail scenes](../../ports/godot/detail_cases.py), 100 matched
exactly on Iris Xe and 103 on GeForce. Both matched all unshaded blends,
including partial alpha, masks and UV2 transforms. On each GPU 128
pixels on an emissive quad differed by one green level. A subtractive
metal differed by one level in one or more channels at 60 pixels on
Iris Xe and 88 on GeForce. Iris Xe also differed by one grayscale level
at 64 pixels across three normal and highlight scenes. Alpha matched
throughout. The comparison caps each scene separately. Other scenes
can differ more, especially when subtractive shading nearly cancels
emission in a dark channel.

All 24 signed light controls matched. With white detail subtracted
from black, three frontal negative lights at energy 20,000 give white
on both GPUs. A fourth overflows the diffuse accumulator. Multiplying
negative overflow by negative albedo gives positive overflow, white
on Iris Xe and black on GeForce. Zero albedo or fully occluded light
still gives black. See [mobile limits](godot_lighting.md#other-limits).
