"""Integration-test runner: render Honk-emitted SPIR-V through the system Vulkan loader.

Uses only Python's standard library. This is test infrastructure, not a runtime
or shader translator. Arguments: vertex.spv fragment.spv output.rgba [size] [device].
"""
import ctypes as C
import os
import sys
from pathlib import Path

U = C.c_uint32
I = C.c_int32
Q = C.c_uint64
F = C.c_float
P = C.c_void_p


def structure(name, fields):
    return type(name, (C.Structure,), {"_fields_": fields})


def info(name, fields):
    return structure(name, [("sType", U), ("pNext", P)] + fields)


Extent = structure("Extent", [("width", U), ("height", U), ("depth", U)])
Extent2 = structure("Extent2", [("width", U), ("height", U)])
Offset2 = structure("Offset2", [("x", I), ("y", I)])
Offset3 = structure("Offset3", [("x", I), ("y", I), ("z", I)])
Rect = structure("Rect", [("offset", Offset2), ("extent", Extent2)])
App = info("App", [("name", C.c_char_p), ("version", U), ("engine", C.c_char_p),
                   ("engineVersion", U), ("apiVersion", U)])
Instance = info("Instance", [("flags", U), ("app", C.POINTER(App)),
                             ("layerCount", U), ("layers", P), ("extCount", U), ("exts", P)])
QueueInfo = info("QueueInfo", [("flags", U), ("family", U), ("count", U), ("priorities", C.POINTER(F))])
Device = info("Device", [("flags", U), ("queueCount", U), ("queues", C.POINTER(QueueInfo)),
                         ("layerCount", U), ("layers", P), ("extCount", U), ("exts", P), ("features", P)])
Properties2 = info("Properties2", [("properties", C.c_uint8 * 824)])
FloatControls = info("FloatControls", [("independence", U * 2), ("preserve", U * 3),
                                      ("denorm", U * 3), ("flush", U * 3), ("rte", U * 3), ("rtz", U * 3)])
QueueProps = structure("QueueProps", [("flags", U), ("count", U), ("timestampBits", U), ("granularity", Extent)])
MemoryType = structure("MemoryType", [("flags", U), ("heap", U)])
Heap = structure("Heap", [("size", Q), ("flags", U)])
MemoryProps = structure("MemoryProps", [("count", U), ("types", MemoryType * 32), ("heapCount", U), ("heaps", Heap * 16)])
Requirements = structure("Requirements", [("size", Q), ("alignment", Q), ("bits", U)])
Allocate = info("Allocate", [("size", Q), ("type", U)])
Image = info("Image", [("flags", U), ("type", U), ("format", U), ("extent", Extent),
                       ("mips", U), ("layers", U), ("samples", U), ("tiling", U), ("usage", U),
                       ("sharing", U), ("familyCount", U), ("families", P), ("layout", U)])
Buffer = info("Buffer", [("flags", U), ("size", Q), ("usage", U), ("sharing", U), ("familyCount", U), ("families", P)])
Range = structure("Range", [("aspect", U), ("mip", U), ("mips", U), ("layer", U), ("layers", U)])
View = info("View", [("flags", U), ("image", P), ("type", U), ("format", U), ("components", U * 4), ("range", Range)])
Attachment = structure("Attachment", [("flags", U), ("format", U), ("samples", U), ("load", U), ("store", U),
                                       ("stencilLoad", U), ("stencilStore", U), ("initial", U), ("final", U)])
AttachmentRef = structure("AttachmentRef", [("attachment", U), ("layout", U)])
Subpass = structure("Subpass", [("flags", U), ("bindPoint", U), ("inputCount", U), ("inputs", P),
                               ("colorCount", U), ("colors", C.POINTER(AttachmentRef)), ("resolve", P),
                               ("depth", P), ("preserveCount", U), ("preserve", P)])
RenderPass = info("RenderPass", [("flags", U), ("attachmentCount", U), ("attachments", C.POINTER(Attachment)),
                                 ("subpassCount", U), ("subpasses", C.POINTER(Subpass)), ("dependencyCount", U), ("dependencies", P)])
Framebuffer = info("Framebuffer", [("flags", U), ("renderPass", P), ("attachmentCount", U),
                                   ("attachments", C.POINTER(P)), ("width", U), ("height", U), ("layers", U)])
Module = info("Module", [("flags", U), ("size", C.c_size_t), ("code", C.POINTER(U))])
Layout = info("Layout", [("flags", U), ("setCount", U), ("sets", P), ("rangeCount", U), ("ranges", P)])
StageInfo = info("StageInfo", [("flags", U), ("stage", U), ("module", P), ("name", C.c_char_p), ("specialization", P)])
VertexInput = info("VertexInput", [("flags", U), ("bindingCount", U), ("bindings", P), ("attributeCount", U), ("attributes", P)])
Assembly = info("Assembly", [("flags", U), ("topology", U), ("restart", U)])
Viewport = structure("Viewport", [("x", F), ("y", F), ("width", F), ("height", F), ("minDepth", F), ("maxDepth", F)])
ViewportState = info("ViewportState", [("flags", U), ("viewportCount", U), ("viewports", C.POINTER(Viewport)),
                                       ("scissorCount", U), ("scissors", C.POINTER(Rect))])
Raster = info("Raster", [("flags", U), ("depthClamp", U), ("discard", U), ("polygon", U), ("cull", U),
                         ("frontFace", U), ("depthBias", U), ("biasConstant", F), ("biasClamp", F), ("biasSlope", F), ("lineWidth", F)])
Multisample = info("Multisample", [("flags", U), ("samples", U), ("sampleShading", U), ("minSampleShading", F),
                                   ("mask", P), ("alphaCoverage", U), ("alphaOne", U)])
BlendAttachment = structure("BlendAttachment", [("enable", U), ("srcColor", U), ("dstColor", U), ("colorOp", U),
                                               ("srcAlpha", U), ("dstAlpha", U), ("alphaOp", U), ("mask", U)])
Blend = info("Blend", [("flags", U), ("logicEnable", U), ("logicOp", U), ("count", U),
                       ("attachments", C.POINTER(BlendAttachment)), ("constants", F * 4)])
Pipeline = info("Pipeline", [("flags", U), ("stageCount", U), ("stages", C.POINTER(StageInfo)),
                             ("vertex", C.POINTER(VertexInput)), ("assembly", C.POINTER(Assembly)), ("tessellation", P),
                             ("viewport", C.POINTER(ViewportState)), ("raster", C.POINTER(Raster)),
                             ("multisample", C.POINTER(Multisample)), ("depth", P), ("blend", C.POINTER(Blend)),
                             ("dynamic", P), ("layout", P), ("renderPass", P), ("subpass", U), ("base", P), ("baseIndex", I)])
Pool = info("Pool", [("flags", U), ("family", U)])
Commands = info("Commands", [("pool", P), ("level", U), ("count", U)])
Begin = info("Begin", [("flags", U), ("inheritance", P)])
PassBegin = info("PassBegin", [("renderPass", P), ("framebuffer", P), ("area", Rect), ("clearCount", U), ("clear", P)])
ImageBarrier = info("ImageBarrier", [("srcAccess", U), ("dstAccess", U), ("oldLayout", U), ("newLayout", U),
                                     ("srcFamily", U), ("dstFamily", U), ("image", P), ("range", Range)])
BufferBarrier = info("BufferBarrier", [("srcAccess", U), ("dstAccess", U), ("srcFamily", U), ("dstFamily", U),
                                       ("buffer", P), ("offset", Q), ("size", Q)])
Layers = structure("Layers", [("aspect", U), ("mip", U), ("layer", U), ("layers", U)])
Copy = structure("Copy", [("offset", Q), ("rowLength", U), ("height", U), ("layers", Layers), ("imageOffset", Offset3), ("extent", Extent)])
Submit = info("Submit", [("waitCount", U), ("waits", P), ("stages", P), ("commandCount", U),
                         ("commands", C.POINTER(P)), ("signalCount", U), ("signals", P)])


def render(vertex, fragment, size, device_index=0):
    lib = C.WinDLL("vulkan-1.dll") if os.name == "nt" else C.CDLL("libvulkan.so.1")
    cleanup = []

    def call(name, *args, result=False):
        fn = getattr(lib, "vk" + name)
        fn.restype = I if result else None
        value = fn(*(U(a) if type(a) is int else a for a in args))
        if result and value != 0:
            raise RuntimeError(f"vk{name}: {value}")

    def create(kind, parent, ci):
        handle = P()
        call("Create" + kind, parent, C.byref(ci), None, C.byref(handle), result=True)
        cleanup.append(("Destroy" + kind, parent, handle, None))
        return handle

    instance, device = P(), P()
    try:
        app = App(sType=0, name=b"Honk shader test", apiVersion=(1 << 22) | (1 << 12))
        layers = (C.c_char_p * 1)(b"VK_LAYER_KHRONOS_validation")
        ci = Instance(sType=1, app=C.pointer(app), layerCount=1, layers=C.cast(layers, P))
        call("CreateInstance", C.byref(ci), None, C.byref(instance), result=True)
        cleanup.append(("DestroyInstance", instance, None))
        n = U()
        call("EnumeratePhysicalDevices", instance, C.byref(n), None, result=True)
        if n.value == 0:
            raise RuntimeError("no Vulkan device")
        devices = (P * n.value)()
        call("EnumeratePhysicalDevices", instance, C.byref(n), devices, result=True)
        if not 0 <= device_index < n.value:
            raise ValueError(f"device {device_index} requested, but only {n.value} devices found")
        physical = P(devices[device_index])
        call("GetPhysicalDeviceQueueFamilyProperties", physical, C.byref(n), None)
        queues = (QueueProps * n.value)()
        call("GetPhysicalDeviceQueueFamilyProperties", physical, C.byref(n), queues)
        family = next(i for i, q in enumerate(queues) if q.flags & 1 and q.count)
        priority = F(1)
        qi = QueueInfo(sType=2, family=family, count=1, priorities=C.pointer(priority))
        extensions = (C.c_char_p * 1)(b"VK_KHR_shader_float_controls")
        di = Device(sType=3, queueCount=1, queues=C.pointer(qi), extCount=1, exts=C.cast(extensions, P))
        call("CreateDevice", physical, C.byref(di), None, C.byref(device), result=True)
        cleanup.append(("DestroyDevice", device, None))
        controls = FloatControls(sType=1000197000)
        properties = Properties2(sType=1000059001, pNext=C.cast(C.pointer(controls), P))
        call("GetPhysicalDeviceProperties2", physical, C.byref(properties))
        if not controls.preserve[1] or not controls.rte[1]:
            raise RuntimeError("device lacks f32 signed-zero/Inf/NaN preservation or round-to-nearest-even")
        queue = P()
        call("GetDeviceQueue", device, family, 0, C.byref(queue))
        memory = MemoryProps()
        call("GetPhysicalDeviceMemoryProperties", physical, C.byref(memory))

        def allocate(obj, kind, flags):
            req = Requirements()
            call("Get" + kind + "MemoryRequirements", device, obj, C.byref(req))
            ix = next(i for i in range(memory.count) if req.bits & (1 << i) and memory.types[i].flags & flags == flags)
            ai = Allocate(sType=5, size=req.size, type=ix)
            mem = P()
            call("AllocateMemory", device, C.byref(ai), None, C.byref(mem), result=True)
            # Memory must outlive the object bound to it during cleanup.
            cleanup.insert(len(cleanup) - 1, ("FreeMemory", device, mem, None))
            call("Bind" + kind + "Memory", device, obj, mem, Q(0), result=True)
            return mem

        image = create("Image", device, Image(sType=14, type=1, format=37, extent=Extent(size, size, 1),
                                              mips=1, layers=1, samples=1, usage=0x11))
        allocate(image, "Image", 0)
        buffer = create("Buffer", device, Buffer(sType=12, size=size * size * 4, usage=2))
        host = allocate(buffer, "Buffer", 6)
        subrange = Range(1, 0, 1, 0, 1)
        view = create("ImageView", device, View(sType=15, image=image, type=1, format=37, range=subrange))
        attachment = Attachment(format=37, samples=1, load=1, store=0, stencilLoad=2, stencilStore=1, final=6)
        ref = AttachmentRef(0, 2)
        subpass = Subpass(colorCount=1, colors=C.pointer(ref))
        renderpass = create("RenderPass", device, RenderPass(sType=38, attachmentCount=1, attachments=C.pointer(attachment),
                                                            subpassCount=1, subpasses=C.pointer(subpass)))
        views = (P * 1)(view)
        framebuffer = create("Framebuffer", device, Framebuffer(sType=37, renderPass=renderpass, attachmentCount=1,
                                                                attachments=views, width=size, height=size, layers=1))

        def shader(path):
            data = Path(path).read_bytes()
            if len(data) % 4 or len(data) < 20:
                raise ValueError("invalid SPIR-V byte length")
            code = (U * (len(data) // 4)).from_buffer_copy(data)
            return create("ShaderModule", device, Module(sType=16, size=len(data), code=code))

        vs, fs = shader(vertex), shader(fragment)
        layout = create("PipelineLayout", device, Layout(sType=30))
        stages = (StageInfo * 2)(StageInfo(sType=18, stage=1, module=vs, name=b"main"),
                                StageInfo(sType=18, stage=16, module=fs, name=b"main"))
        vi, assembly = VertexInput(sType=19), Assembly(sType=20, topology=3)
        viewport, rect = Viewport(0, 0, size, size, 0, 1), Rect(Offset2(0, 0), Extent2(size, size))
        vp = ViewportState(sType=22, viewportCount=1, viewports=C.pointer(viewport), scissorCount=1, scissors=C.pointer(rect))
        raster, ms = Raster(sType=23, lineWidth=1), Multisample(sType=24, samples=1)
        ba = BlendAttachment(mask=15)
        blend = Blend(sType=26, count=1, attachments=C.pointer(ba))
        pi = Pipeline(sType=28, stageCount=2, stages=stages, vertex=C.pointer(vi), assembly=C.pointer(assembly),
                      viewport=C.pointer(vp), raster=C.pointer(raster), multisample=C.pointer(ms), blend=C.pointer(blend),
                      layout=layout, renderPass=renderpass, baseIndex=-1)
        pipeline = P()
        call("CreateGraphicsPipelines", device, None, 1, C.byref(pi), None, C.byref(pipeline), result=True)
        cleanup.append(("DestroyPipeline", device, pipeline, None))
        pool = create("CommandPool", device, Pool(sType=39, family=family))
        ci = Commands(sType=40, pool=pool, count=1)
        cmd = P()
        call("AllocateCommandBuffers", device, C.byref(ci), C.byref(cmd), result=True)
        begin = Begin(sType=42, flags=1)
        call("BeginCommandBuffer", cmd, C.byref(begin), result=True)
        clear = (F * 4)(1, 0, 1, 1)
        pb = PassBegin(sType=43, renderPass=renderpass, framebuffer=framebuffer, area=rect, clearCount=1, clear=C.cast(clear, P))
        call("CmdBeginRenderPass", cmd, C.byref(pb), 0)
        call("CmdBindPipeline", cmd, 0, pipeline)
        call("CmdDraw", cmd, 3, 1, 0, 0)
        call("CmdEndRenderPass", cmd)
        ib = ImageBarrier(sType=45, srcAccess=0x100, dstAccess=0x800, oldLayout=6, newLayout=6,
                          srcFamily=0xffffffff, dstFamily=0xffffffff, image=image, range=subrange)
        call("CmdPipelineBarrier", cmd, 0x400, 0x1000, 0, 0, None, 0, None, 1, C.byref(ib))
        region = Copy(layers=Layers(1, 0, 0, 1), extent=Extent(size, size, 1))
        call("CmdCopyImageToBuffer", cmd, image, 6, buffer, 1, C.byref(region))
        bb = BufferBarrier(sType=44, srcAccess=0x1000, dstAccess=0x2000, srcFamily=0xffffffff,
                           dstFamily=0xffffffff, buffer=buffer, size=size * size * 4)
        call("CmdPipelineBarrier", cmd, 0x1000, 0x4000, 0, 0, None, 1, C.byref(bb), 0, None)
        call("EndCommandBuffer", cmd, result=True)
        submit = Submit(sType=4, commandCount=1, commands=C.pointer(cmd))
        call("QueueSubmit", queue, 1, C.byref(submit), None, result=True)
        call("QueueWaitIdle", queue, result=True)
        mapped = P()
        call("MapMemory", device, host, Q(0), Q(size * size * 4), 0, C.byref(mapped), result=True)
        pixels = C.string_at(mapped, size * size * 4)
        call("UnmapMemory", device, host)
        return pixels
    finally:
        if device:
            call("DeviceWaitIdle", device, result=True)
        for action in reversed(cleanup):
            call(*action)


if __name__ == "__main__":
    size = int(sys.argv[4]) if len(sys.argv) > 4 else 8
    device = int(sys.argv[5]) if len(sys.argv) > 5 else 0
    Path(sys.argv[3]).write_bytes(render(sys.argv[1], sys.argv[2], size, device))
