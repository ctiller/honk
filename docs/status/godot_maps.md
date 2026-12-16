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

## Honk

Set `MeshInstance3D.maps` to a [spatial::MaterialMaps](../../ports/godot/node_3d.honk).
Each of `roughness`, `metallic` and `ao` takes a `spatial::ChannelMap`
with a scene texture ID (`-1` for absent) and a `spatial::TextureChannel`.
Assigning an occlusion texture enables it. Set `ao_light_affect` and
`ao_on_uv2` on the maps and the shared UV2 transform on `emission_map`.
For packed input use the same ID with channels `Green`, `Blue` and `Red`
respectively and set both material multipliers to one.

The [batch](../../ports/godot/mesh_textures.honk) stores one linear
copy per texture ID. Using the same PNG as albedo or emission also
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
