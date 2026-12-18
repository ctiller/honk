"""Directional light scattering in mobile fog and the fog-only sky."""
if __package__:
    from .fog_cases import stage
    from .primitive_cases import packed
else:
    from fog_cases import stage
    from primitive_cases import packed


def sun_cases():
    dense = "fog_density = 16"
    scatter = "fog_sun_scatter = 1"
    black = "fog_light_energy = 0"
    depth = "fog_mode = 1\nfog_depth_begin = 2\nfog_depth_end = 4"
    lamp = "DirectionalLight3D"

    def draw(*props, extra="", angle=180, power=0.25, **kw):
        return stage(*props, kind=lamp, angle=angle, extra=extra + "\n", energy=power, **kw)

    def sunlight(i, fields=""):
        return (f'[node name="Light{i}" type="DirectionalLight3D" parent="."]\n'
                f'light_energy = 0.025\nrotation_degrees = Vector3(0,180,0)\n{fields}\n')

    for opaque in (False, True):
        tag = "solid-" if opaque else "alpha-"
        for perspective in (False, True):
            for a in (0, 90, 135, 150, 175, 180, 193, 240):
                yield tag + f"yaw-{perspective}-{a}", draw(black, dense, scatter, angle=a, perspective=perspective), opaque
        for angle in (-40, -20, -3, 15, 25, 50):
            src = draw(black, dense, scatter).replace("Vector3(0,180,0)", f"Vector3({angle},180,0)")
            yield tag + f"pitch-{angle}", src, opaque
        for a in (0, 0.00099, 0.001, 0.00101, 0.01, 0.2, 0.5, 0.75, 1):
            yield tag + f"amount-{a}", draw(black, dense, f"fog_sun_scatter = {a}", power=0.5), opaque
        for key, mode in (("negative", "light_negative = true"), ("mask", "light_cull_mask = 0"),
                          ("layer", "layers = 1048576"), ("hidden", "visible = false"), ("red", "light_color = Color(1,0,0,1)"),
                          ("color", "light_color = Color(0.25,0.5,0.75,1)"), ("light-only", "sky_mode = 1"),
                          ("sky-only", "sky_mode = 2"), ("both", "sky_mode = 0")):
            yield tag + key, draw(black, dense, scatter, extra=mode), opaque
        for i in range(1, 11):
            all_suns = "".join(sunlight(j) for j in range(i))
            split = "".join(sunlight(j, f"sky_mode = {j % 3}") for j in range(i))
            yield tag + f"suns-{i}", stage(black, dense, scatter, extra=all_suns), opaque
            yield tag + f"split-{i}", stage(black, dense, scatter, extra=split), opaque
        for i in (0, 1, 2):
            yield tag + f"direct-{i}", draw(black, depth, scatter, angle=0, extra=f"sky_mode = {i}"), opaque
        for i in (0, 0.25, 0.5, 0.75, 1):
            yield tag + f"sky-{i}", draw(depth, scatter, f"fog_sky_affect = {i}"), opaque
            yield tag + f"aerial-{i}", draw(depth, scatter, f"fog_aerial_perspective = {i}"), opaque
            yield tag + f"energy-{i}", draw(depth, scatter, f"fog_light_energy = {i}"), opaque
        for key, mat in (("plain", "shading_mode = 0"), ("disabled", "disable_fog = true"),
                         ("emission", "emission_enabled = true\nemission = Color(0,1,0,1)")):
            yield tag + key, draw(black, depth, scatter, material=mat), opaque
        yield tag + "height", draw(black, "fog_height_density = -2", scatter), opaque
        scene = draw(black, dense, scatter)
        yield tag + "frustum", scene.replace("projection = 1\nsize = 2",
                                             "projection = 2\nsize = 0.06\nfrustum_offset = Vector2(0.02,0.01)"), opaque
        mesh = 'mesh = SubResource("mesh")'
        yield tag + "no-mesh", scene.replace(mesh, "visible = false\n" + mesh), opaque
        yield tag + "no-sun", stage(black, dense, scatter), opaque
        yield tag + "sky-negative", draw(dense, scatter, extra="light_negative = true"), opaque
        yield tag + "shape", draw(black, depth, scatter, shape="SphereMesh"), opaque
        for amount in (0.00099, 0.001, 0.00101, 2, 4):
            yield tag + f"energy-scatter-{amount}", draw(black, dense, f"fog_sun_scatter = {amount}", power=8), opaque
        model = '[node name="Model"'
        tilted = draw(black, dense, scatter, angle=161, perspective=True)
        yield tag + "tilted", tilted.replace(model, "rotation_degrees = Vector3(18,-15,0)\n" + model), opaque
        lights = "".join(sunlight(i, "sky_mode = 1" if i < 8 else "sky_mode = 2") for i in range(10))
        yield tag + "sky-limit", stage(black, dense, scatter, extra=lights), opaque
        yield tag + "point-light", stage(black, dense, scatter, kind="OmniLight3D"), opaque


def add_sun(work, corpus):
    for label, source, opaque in sun_cases():
        name = f"sun-{label}"
        path = name + ".tscn"
        (work / "primitive" / path).write_text(source)
        corpus[name] = packed(path, (), opaque=opaque)


def validate_sun(frames):
    center = 4 * (16 * 48 + 24)
    black = bytes((0, 0, 0, 255))
    for prefix in ("sun-alpha-", "sun-solid-"):
        def frame(label):
            return frames[prefix + label]

        def same(label, *others):
            for other in others:
                if frame(label) != frame(other):
                    raise AssertionError(f"{prefix}{label} differs from {other}")

        def distinct(labels):
            states = [frame(label) for label in labels]
            if len(set(states)) != len(states):
                raise AssertionError(f"lost sun variation in {prefix}{labels}")

        same("no-sun", "hidden", "negative", "layer", "point-light", "amount-0",
             "energy-scatter-0.00099", "amount-0.00099", "direct-2")
        same("both", "mask", "yaw-False-180", "amount-0.5")
        same("direct-0", "direct-1")
        same("suns-8", "suns-9", "suns-10")
        same("split-8", "split-9", "split-10")
        same("aerial-0", "energy-1", "sky-1")
        same("sky-only", "disabled")
        distinct(["suns-" + str(i) for i in range(1, 9)])
        distinct([f"pitch-{i}" for i in (-40, -20, -3, 15, 25, 50)])
        distinct(["both", "no-sun", "color", "red", "shape", "frustum", "tilted"])
        distinct(["no-sun", "energy-scatter-0.001", "energy-scatter-0.00101"])
        if frame("no-sun")[center:center + 4] != black or frame("both")[center:center + 4] != bytes((229, 229, 229, 255)):
            raise AssertionError("lost on-axis scatter or black fog")
        opaque = prefix == "sun-solid-"
        for y in range(32):
            for x in range(48):
                p = 4 * (48 * y + x)
                surface = 8 <= x < 40 and 8 <= y < 24

                def pixel(label):
                    return frame(label)[p:p + 4]

                for test, base in (("light-only", "both" if surface else "no-sun"),
                                   ("sky-only", "no-sun" if surface else "both"),
                                   ("sky-limit", "suns-8" if surface else "no-sun"),
                                   ("split-10", "suns-6" if surface else "suns-4")):
                    if pixel(test) != pixel(base):
                        raise AssertionError(f"{prefix}{test} at {x},{y} differs from {base}")
                if not surface:
                    if pixel("energy-scatter-0.001") != pixel("no-sun"):
                        raise AssertionError("sky scatter threshold was inclusive")
                    if pixel("suns-4") != pixel("suns-8") or pixel("both") != pixel("no-mesh"):
                        raise AssertionError("sky changed with extra suns or geometry")
                if pixel("both")[3] != (255 if surface or opaque else 0):
                    raise AssertionError("scatter changed viewport alpha")
    if frames["sun-solid-energy-scatter-0.00101"] == frames["sun-solid-energy-scatter-0.001"]:
        raise AssertionError("missing sky response above threshold")
