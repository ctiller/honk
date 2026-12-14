"""Record boundaries for the variable-length offscreen scene traces."""
import struct

if __package__:
    from .mesh_cases import name_record
else:
    from mesh_cases import name_record


def playback_records(corpus, data):
    offset = 0
    records = {}
    for frame in corpus:
        if frame.startswith("playback "):
            size, = struct.unpack_from("<I", data, offset)
            end = offset + 4 + size
            count, = struct.unpack_from("<I", data, end + 13)
            records[frame] = data[offset:end + 17 + count]
            offset = end + 17 + count
    if not records or offset != len(data):
        raise AssertionError("incomplete playback trace")
    return records


def camera_records(corpus, data):
    records = {}
    offset = 0
    for frame in corpus:
        if frame.startswith("camera "):
            size = struct.calcsize("<i19f" if frame.startswith("camera motion") else "<i16f")
            if frame.startswith(("camera parallax ", "camera motion parallax ")):
                if offset + size + 4 > len(data):
                    raise AssertionError(f"missing parallax count: {frame}")
                count, = struct.unpack_from("<I", data, offset + size)
                if not count:
                    raise AssertionError(f"empty parallax trace: {frame}")
                size += 4 + count * struct.calcsize("<IIi10f")
            if frame.startswith("camera control "):
                count, = struct.unpack_from("<I", data, offset + size)
                if not count:
                    raise AssertionError(f"empty control trace: {frame}")
                size += 4 + count * struct.calcsize("<II14f")
            size += name_record(frame, data, offset + size)
            records[frame] = data[offset:offset + size]
            offset += size
    if not records or len(data) != offset:
        raise AssertionError("incomplete camera trace")
    return records
