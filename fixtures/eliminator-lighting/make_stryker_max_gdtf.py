"""Builds Eliminator_Lighting@Stryker_Max.gdtf (GDTF 1.2) for Pult's fixture library.

Usage: python3 make_stryker_max_gdtf.py <out.gdtf>

Eliminator Lighting (ADJ) Stryker Max: 6 x 40 W RGBW wash with motorised zoom and
a ring of 60 x 0.5 W RGB LEDs around it ("Glory"). Built from Eliminator's user
manual, document version 1.1 (17 June 2024): DMX traits on pages 22-23, specifications
page 26, drawings page 27.

Geometry: two lights in the head, so Pult makes two cells of them:
  Main   the six LEDs, with zoom, shutter, colour temperature and dimmer (cell 1)
  Ring   the LED ring with its own RGB and dimmer (cell 2). BeamType Glow: it is
         seen, but throws no beam. Its shape is a small glTF ring made below.
"""
import json, math, struct, sys, zipfile
from xml.sax.saxutils import quoteattr as q

OUT = sys.argv[1]
FT_ID = "B8E0A5D4-3C17-4F62-9D2B-51A7C6E48F09"
DATE = (2026, 12, 29, 12, 0, 0)

# Sizes (x, y, z) in metres, read off the manual's drawings: 370 mm tall, 265 mm
# over the yoke, head 185 mm across and 208 mm long, base 180 mm deep. How they
# split between base, yoke and head is measured on the drawing, so about right.
# GDTF frame: hangs from Z = 0, light goes -Z.
BASE = (0.230, 0.180, 0.090)
YOKE = (0.265, 0.080, 0.215)
HEAD = (0.185, 0.185, 0.208)
TILT_AXIS = -0.265
FRONT = -HEAD[2] / 2
# The head's rim (Pult draws it from 86 % of the radius outwards) is the ring.
RING_OUT, RING_IN, RING_THICK = 0.092, 0.080, 0.004
LED_CIRCLE, LED_RADIUS = 0.047, 0.022   # not in the manual, estimated

# Zoom: the manual gives 4-55 deg and says only "minimum to maximum" for the DMX
# channel. ADJ's own GDTF file says 0 = 55 deg, 255 = 4 deg; taken from there.
WIDE, NARROW = 55, 4
# The maker gives no lumens. 6 x 40 W RGBW at about 25 lm/W.
LUMENS = 6000


def pos(x=0.0, y=0.0, z=0.0):
    return f"{{1,0,0,{x:.6f}}}{{0,1,0,{y:.6f}}}{{0,0,1,{z:.6f}}}{{0,0,0,1}}"


def ring_glb(outer, inner, thick, n=48):
    """A flat ring as a glTF binary file. glTF is y up, so it lies in x/z."""
    pts, idx = [], []
    for i in range(n):
        a = 2 * math.pi * i / n
        for r, y in ((outer, thick / 2), (inner, thick / 2), (inner, -thick / 2), (outer, -thick / 2)):
            pts.append((r * math.cos(a), y, r * math.sin(a)))
    for i in range(n):
        a, b = 4 * i, 4 * ((i + 1) % n)
        for k in range(4):
            m = (k + 1) % 4
            idx += [a + k, b + k, b + m, a + k, b + m, a + m]
    pb = b"".join(struct.pack("<3f", *p) for p in pts)
    ib = b"".join(struct.pack("<H", i) for i in idx)
    ib += b"\0" * (-len(ib) % 4)
    lo = [min(p[k] for p in pts) for k in range(3)]
    hi = [max(p[k] for p in pts) for k in range(3)]
    head = json.dumps({
        "asset": {"version": "2.0", "generator": "Pult make_stryker_max_gdtf.py"},
        "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"mesh": 0, "name": "Ring"}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "indices": 1}]}],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": len(pts), "type": "VEC3", "min": lo, "max": hi},
            {"bufferView": 1, "componentType": 5123, "count": len(idx), "type": "SCALAR"}],
        "bufferViews": [{"buffer": 0, "byteOffset": 0, "byteLength": len(pb), "target": 34962},
                        {"buffer": 0, "byteOffset": len(pb), "byteLength": len(idx) * 2, "target": 34963}],
        "buffers": [{"byteLength": len(pb) + len(ib)}]}, separators=(",", ":")).encode()
    head += b" " * (-len(head) % 4)
    chunks = struct.pack("<II", len(head), 0x4E4F534A) + head + struct.pack("<II", len(pb + ib), 0x004E4942) + pb + ib
    return struct.pack("<III", 0x46546C67, 2, 12 + len(chunks)) + chunks


# ---- channel functions -------------------------------------------------------
def fn(name, attr, frm=0, phys=(0, 1), sets=()):
    return dict(name=name, attr=attr, frm=frm, phys=phys, sets=sets)


CCT = ["2800K", "3200K", "3600K", "4500K", "5000K", "5600K", "6200K", "6800K", "7500K", "8500K"]
GLORY = [("Off", 0), ("Single LED", 16), ("3 LEDs", 36), ("6 LEDs", 56), ("12 LEDs", 76), ("3 LEDs, 4 modules", 96),
         ("6 LEDs, 4 modules", 116), ("4 modules", 136), ("Loop fill", 156), ("RGB 3 colours rainbow", 176),
         ("RGB 3 colours", 196), ("Rainbow", 216), ("Segment", 236)]
COLS = {"R": "Red", "G": "Green", "B": "Blue", "W": "White"}


def rgb(geo, cols):
    return [(geo, f"ColorAdd_{c}", [fn(COLS[c], f"ColorAdd_{c}")], 1, 0) for c in cols]


def channels(big):
    """(geometry, attribute, functions, bytes, default) in DMX order; `big` = the 26-channel mode."""
    n, mid = (2, 32768) if big else (1, 128)
    # Pan and tilt degrees as in ADJ's GDTF file: the manual gives only 540 and 190 deg.
    out = [("Yoke", "Pan", [fn("Pan", "Pan", phys=(-360, 180))], n, mid),
           ("Head", "Tilt", [fn("Tilt", "Tilt", phys=(95, -95))], n, mid)]
    out += rgb("Main", "RGBW")
    if big:
        out += [("Main", "HSB_Hue", [fn("Hue", "HSB_Hue", phys=(0, 360))], 1, 0),
                ("Main", "HSB_Saturation", [fn("Saturation", "HSB_Saturation")], 1, 0),
                ("Main", "Color1", [fn("CCT presets", "Color1", sets=[("No function", 0)] + [
                    (k, 1 if i == 0 else 28 * i) for i, k in enumerate(CCT)])], 1, 0)]
    out += [("Main", "ColorMacro1", [fn("Color macros", "ColorMacro1", sets=[("Off", 0), ("Macro 1-255", 1)])], 1, 0),
            ("Main", "Effects1", [fn("Effect", "Effects1", sets=[
                ("Off", 0), ("Wave", 1), ("Dream", 101), ("Color chase", 201)])], 1, 0)]
    out += rgb("Ring", "RGB")
    out += [("Ring", "Dimmer", [fn("Ring dimmer", "Dimmer")], 1, 0),
            ("Ring", "Effects1", [fn("Ring effect", "Effects1", sets=GLORY)], 1, 0),
            ("Ring", "Effects1Rate", [fn("Ring effect speed", "Effects1Rate")], 1, 0),
            ("Main", "Zoom", [fn("Zoom wide to narrow", "Zoom", phys=(WIDE, NARROW))], 1, 127),
            ("Main", "BeamShaperPos", [
                fn("Position", "BeamShaperPos", phys=(0, 360)),
                fn("Rotate CW", "BeamShaperPosRotate", 128, (100, 1), [("CW fast to slow", 128)]),
                fn("Stop", "BeamShaperPosRotate", 191, (0, 0), [("Stop", 191)]),
                fn("Rotate CCW", "BeamShaperPosRotate", 193, (-1, -100), [("CCW slow to fast", 193)])], 1, 0),
            ("Main", "Shutter1", [
                fn("Closed", "Shutter1", 0, (0, 0), [("Closed", 0)]),
                fn("Strobe", "Shutter1Strobe", 4, (1, 20), [("Strobe slow to fast", 4)]),
                fn("Pulse", "Shutter1StrobePulseOpen", 128, (1, 20), [("Pulse slow to fast", 128)]),
                fn("Random", "Shutter1StrobeRandom", 192, (1, 20), [("Random strobe slow to fast", 192)]),
                fn("Open", "Shutter1", 252, (1, 1), [("Open", 252)])], 1, 252),
            ("Main", "Dimmer", [fn("Dimmer", "Dimmer")], n, 0),
            ("Base", "PositionMSpeed", [fn("P/T speed fast to slow", "PositionMSpeed")], 1, 0),
            ("Base", "Function", [fn("Reset", "Function", sets=[
                ("Off", 0), ("No function", 22), ("Reset effect (hold 3 s)", 26),
                ("Reset pan/tilt (hold 3 s)", 77), ("Reset all (hold 3 s)", 129)])], 1, 0)]
    return out


MODES = [("26ch", "26 channels: 16-bit pan, tilt and dimmer, hue/saturation, CCT presets", channels(True)),
         ("20ch", "20 channels", channels(False))]
for name, _, chans in MODES:
    assert sum(c[3] for c in chans) == int(name[:2]), name

ATTRS = {  # name: (pretty, feature, activation group, physical unit)
    "Pan": ("P", "Position.PanTilt", "PanTilt", "Angle"),
    "Tilt": ("T", "Position.PanTilt", "PanTilt", "Angle"),
    "PositionMSpeed": ("Pos MSpeed", "Control.Control", None, "Time"),
    "Zoom": ("Zoom", "Focus.Focus", None, "Angle"),
    "Dimmer": ("Dim", "Dimmer.Dimmer", None, "LuminousIntensity"),
    "Shutter1": ("Sh1", "Beam.Beam", None, None),
    "Shutter1Strobe": ("Strobe1", "Beam.Beam", None, "Frequency"),
    "Shutter1StrobePulseOpen": ("Pulse Open1", "Beam.Beam", None, "Frequency"),
    "Shutter1StrobeRandom": ("Random1", "Beam.Beam", None, "Frequency"),
    "BeamShaperPos": ("Inner Rotate", "Beam.Beam", None, "Angle"),
    "BeamShaperPosRotate": ("Inner Rotate Rot", "Beam.Beam", None, "AngularSpeed"),
    "ColorAdd_R": ("R", "Color.RGB", "ColorRGB", "ColorComponent"),
    "ColorAdd_G": ("G", "Color.RGB", "ColorRGB", "ColorComponent"),
    "ColorAdd_B": ("B", "Color.RGB", "ColorRGB", "ColorComponent"),
    "ColorAdd_W": ("W", "Color.RGB", "ColorRGB", "ColorComponent"),
    "HSB_Hue": ("Hue", "Color.HSB", None, "Angle"),
    "HSB_Saturation": ("Sat", "Color.HSB", None, None),
    "Color1": ("CCT", "Color.Color", None, None),
    "ColorMacro1": ("Color Macro", "Color.Color", None, None),
    "Effects1": ("FX1", "Control.Control", None, None),
    "Effects1Rate": ("FX1 Rate", "Control.Control", None, None),
    "Function": ("Reset", "Control.Control", None, None),
}
FEATURES = {"Dimmer": ["Dimmer"], "Position": ["PanTilt"], "Color": ["Color", "RGB", "HSB"],
            "Beam": ["Beam"], "Focus": ["Focus"], "Control": ["Control"]}

x = []
w = x.append
w('<?xml version="1.0" encoding="UTF-8" standalone="no" ?>')
w('<GDTF DataVersion="1.2">')
desc = ("Eliminator Lighting Stryker Max, 6 x 40 W RGBW wash with zoom and an RGB LED ring. Built from the Eliminator "
        "user manual v1.1, both modes (26 and 20 channels). Unofficial, made for Pult, not from Eliminator or ADJ.")
w(f'  <FixtureType CanHaveChildren="Yes" Description={q(desc)} FixtureTypeID="{FT_ID}" LongName="Stryker Max" '
  f'Manufacturer="Eliminator Lighting" Name="Stryker Max" RefFT="" ShortName="StrykerMax" Thumbnail="">')
w('    <AttributeDefinitions>')
w('      <ActivationGroups><ActivationGroup Name="ColorRGB"/><ActivationGroup Name="PanTilt"/></ActivationGroups>')
w('      <FeatureGroups>')
for fg, fs in FEATURES.items():
    w(f'        <FeatureGroup Name="{fg}" Pretty="{fg}">' + "".join(f'<Feature Name="{f}"/>' for f in fs) + '</FeatureGroup>')
w('      </FeatureGroups>')
w('      <Attributes>')
for n, (pretty, feat, ag, unit) in ATTRS.items():
    extra = (f' ActivationGroup="{ag}"' if ag else "") + f' PhysicalUnit="{unit or "None"}"'
    w(f'        <Attribute Feature="{feat}" Name="{n}" Pretty={q(pretty)}{extra}/>')
w('      </Attributes>')
w('    </AttributeDefinitions>')
w('    <Wheels/>')
w('    <PhysicalDescriptions>')
w('      <Emitters/><Filters/><ColorSpace Mode="sRGB"/><DMXProfiles/><CRIs/>')
w('      <Properties><OperatingTemperature High="45.000000" Low="0.000000"/><Weight Value="7.500000"/>'
  '<PowerConsumption Connector="PowerIn" PowerFactor="0.900000" Value="260.000000" VoltageHigh="240.000000" VoltageLow="100.000000" FrequencyHigh="60.000000" FrequencyLow="50.000000"/></Properties>')
w('    </PhysicalDescriptions>')
w('    <Models>')
RING = (2 * RING_OUT, 2 * RING_OUT, RING_THICK)
for name, prim, file, (l, d, h) in (("Base", "Base", "", BASE), ("Yoke", "Yoke", "", YOKE), ("Head", "Head", "", HEAD),
                                    ("Ring", "Undefined", "Ring", RING)):
    w(f'      <Model File="{file}" Height="{h:.6f}" Length="{l:.6f}" Name="{name}" PrimitiveType="{prim}" Width="{d:.6f}"/>')
w('    </Models>')


def beam(name, kind, radius, angle, field, lumens, watts, position, model=""):
    return (f'<Beam BeamAngle="{angle:.6f}" BeamRadius="{radius:.6f}" BeamType="{kind}" ColorRenderingIndex="80" '
            f'ColorTemperature="6500.000000" FieldAngle="{field:.6f}" LampType="LED" LuminousFlux="{lumens:.6f}" '
            f'{model}Name={q(name)} PowerConsumption="{watts:.6f}" Position="{position}" '
            f'RectangleRatio="1.777700" ThrowRatio="1.000000"/>')


w('    <Geometries>')
w(f'      <Geometry Model="Base" Name="Base" Position="{pos()}">')
w(f'        <Axis Model="Yoke" Name="Yoke" Position="{pos(z=-BASE[2])}">')
w(f'          <Axis Model="Head" Name="Head" Position="{pos(z=TILT_AXIS + BASE[2])}">')
w(f'            <Geometry Name="Main" Position="{pos()}">')
for i in range(6):
    a = 2 * math.pi * i / 6
    at = pos(LED_CIRCLE * math.cos(a), LED_CIRCLE * math.sin(a), FRONT + 0.007)
    w('              ' + beam(f"LED {i + 1}", "Wash", LED_RADIUS, WIDE, WIDE, LUMENS / 6, 40, at))
w('            </Geometry>')
w('            ' + beam("Ring", "Glow", RING_OUT, 120, 120, 300, 30, pos(z=FRONT - RING_THICK / 2), 'Model="Ring" '))
w('          </Axis>')
w('        </Axis>')
w('      </Geometry>')
w('    </Geometries>')
w('    <DMXModes>')
for mname, mdesc, chans in MODES:
    w(f'      <DMXMode Description={q(mdesc)} Geometry="Base" Name={q(mname)}>')
    w('        <DMXChannels>')
    off = 1
    for geo, attr, funcs, n, default in chans:
        offset = ",".join(str(off + k) for k in range(n))
        off += n
        first = next(f for f in reversed(funcs) if f["frm"] <= default)
        initial = f"{geo}_{attr}.{attr}." + first["name"]
        w(f'          <DMXChannel DMXBreak="1" Geometry={q(geo)} Highlight="None" '
          f'InitialFunction={q(initial)} Offset="{offset}">')
        w(f'            <LogicalChannel Attribute="{attr}" DMXChangeTimeLimit="0.000000" Master="None" MibFade="0.000000" Snap="No">')
        for f in funcs:
            pf, pt = f["phys"]
            w(f'              <ChannelFunction Attribute="{f["attr"]}" CustomName="" DMXFrom="{f["frm"]}/{n}" Default="{default if f is first else f["frm"]}/{n}" '
              f'Max="{max(pf, pt):.6f}" Min="{min(pf, pt):.6f}" Name={q(f["name"])} OriginalAttribute="" PhysicalFrom="{pf:.6f}" '
              f'PhysicalTo="{pt:.6f}" RealAcceleration="0.000000" RealFade="0.000000">')
            for nm, frm in f["sets"]:
                w(f'                <ChannelSet DMXFrom="{frm}/{n}" Name={q(nm)}/>')
            w('              </ChannelFunction>')
        w('            </LogicalChannel>')
        w('          </DMXChannel>')
    w('        </DMXChannels>')
    w('        <Relations/>')
    w('        <FTMacros/>')
    w('      </DMXMode>')
w('    </DMXModes>')
w('    <Revisions>')
w('      <Revision Date="2026-12-29T12:00:00" ModifiedBy="Pult" Text="Built from the Eliminator Stryker Max user manual v1.1" UserID="0"/>')
w('    </Revisions>')
w('    <FTPresets/>')
w('    <Protocols/>')
w('  </FixtureType>')
w('</GDTF>')

xml = "\n".join(x) + "\n"
with zipfile.ZipFile(OUT, "w", zipfile.ZIP_DEFLATED) as z:
    for name, data in (("description.xml", xml), ("models/gltf/Ring.glb", ring_glb(RING_OUT, RING_IN, RING_THICK))):
        info = zipfile.ZipInfo(name, date_time=DATE)
        info.compress_type = zipfile.ZIP_DEFLATED
        z.writestr(info, data)
print("wrote", OUT, len(xml), "bytes xml")
