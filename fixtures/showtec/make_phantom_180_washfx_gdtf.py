"""Builds Showtec@Phantom_180_WashFX.gdtf (GDTF 1.2) for Pult's fixture library.

Usage: python3 make_phantom_180_washfx_gdtf.py <out.gdtf>

Showtec (Highlite) Phantom 180 WashFX, product code 40002: 180 W RGBL wash with
motorised zoom and 24 RGB pixels in a ring behind the lens. Built from the user
manual V1.0 (EN): DMX channels on pages 36-49, LED order page 36, specifications
pages 12-13, drawings page 14.

Geometry: two top-level geometries, so each mode gets the cells it really has:
  Base         28CH / 34CH: Main (cell 1) and Ring (cell 2), all pixels together
  Base Pixel   95CH: Main (cell 1), Ring Master (cell 2, dimmer and strobe of the
               ring) and Pixel 1-24 (cells 3-26). Relations say that the master
               works on every pixel.
The pixels are BeamType Glow: seen, but without a beam.
"""
import math, sys, zipfile
from xml.sax.saxutils import quoteattr as q

OUT = sys.argv[1]
FT_ID = "6A2D9E37-51C4-4B8F-A07E-93F1D8C25B40"
DATE = (2026, 12, 29, 12, 0, 0)

# Sizes (x, y, z) in metres from the drawings: 479 mm tall, yoke 300 mm, base
# 328 x 236 mm, head 198 mm across and 301 mm long. Base and yoke height are
# measured on the drawing. GDTF frame: hangs from Z = 0, light goes -Z.
BASE = (0.328, 0.236, 0.113)
YOKE = (0.300, 0.105, 0.250)
HEAD = (0.198, 0.198, 0.301)
TILT_AXIS = -0.326
LENS_Z = -0.143
# The front lens is 164 mm; the pixels shine through its edge, so the main light
# is drawn a little smaller. Both radii are estimates.
MAIN_RADIUS, PIXEL_CIRCLE, PIXEL_RADIUS = 0.060, 0.072, 0.008

# Half-peak (beam) angles; the field is 33.3 to 8.5 deg.
WIDE, NARROW = 27, 4.8
LUMENS = 3884


def pos(x=0.0, y=0.0, z=0.0):
    return f"{{1,0,0,{x:.6f}}}{{0,1,0,{y:.6f}}}{{0,0,1,{z:.6f}}}{{0,0,0,1}}"


def pixel_xy(i):
    """Pixel 1..24: 1 is left, 7 on top, clockwise. The drawing shows the front of
    a standing fixture; seen from there, left is +X and up is +Y in the GDTF frame."""
    a = math.pi - 2 * math.pi * (i - 1) / 24
    return -math.cos(a) * PIXEL_CIRCLE, math.sin(a) * PIXEL_CIRCLE


# ---- channel functions -------------------------------------------------------
def fn(name, attr, frm=0, phys=(0, 1), sets=()):
    return dict(name=name, attr=attr, frm=frm, phys=phys, sets=sets)


NAMES = ["Deep Amber", "Daylight White", "Lavender", "Pink Red", "Magenta", "Deep Violet", "Violet", "Congo Blue",
         "Ultra Deep Blue", "Deep Blue", "Royal Blue", "Blue", "Blue Cyan", "Cyan", "Deep Cyan", "Turquoise",
         "Turquoise Blue", "Aquamarine", "Green Cyan", "Sea Green", "Saturated Green", "Green", "Yellow Green",
         "Lime Green", "Lime", "Chartreuse", "Pale Green Yellow", "Straw Yellow", "Emerald Green", "Yellow",
         "Golden Yellow", "Amber", "Red Amber", "Ice White"]
COLORS = [("No function", 0)] + [(n, 5 * i) for i, n in enumerate(NAMES, start=1)] + [
    ("White 3200K", 175), ("White 4000K", 176), ("White 5600K", 177), ("White 6500K", 178), ("No function", 179),
    ("Color fade fast to slow", 180), ("Stop at current color", 202), ("Color fade CCW fast to slow", 208),
    ("No function", 230), ("Color jump fast to slow", 235), ("No function", 250)]
PATTERNS = [("No function", 0)] + [(f"Pattern {n}", n) for n in range(1, 256)]
MACROS = [("No function", 0)] + [(f"Macro {n}", 5 * n + 1) for n in range(1, 43)] + [("Macro 43 (main macro)", 216)]
CONTROL = [("No function", 0), ("Pan reverse", 5), ("Pan normal", 10), ("Tilt reverse", 15), ("Tilt normal", 20),
           ("Reserved", 25), ("Blackout on P/T off", 35), ("Blackout on P/T on", 40), ("Reserved", 45),
           ("Preset color HTP off", 75), ("Preset color HTP on", 80), ("Reserved", 85), ("DMX fail: hold", 105),
           ("DMX fail: off", 110), ("Dimmer mode fast", 115), ("Dimmer mode smooth", 120), ("Reserved", 125),
           ("Dimmer linear", 130), ("Dimmer square", 135), ("Reserved", 140), ("PWM 600 Hz", 150),
           ("PWM 1200 Hz", 155), ("PWM 2000 Hz", 160), ("PWM 4000 Hz", 165), ("PWM 6000 Hz", 170),
           ("PWM 15000 Hz", 175), ("Reserved", 180), ("Reset P/T", 200), ("Reserved", 205), ("Reset zoom", 220),
           ("Reserved", 225), ("Reset all", 235), ("Full mode", 240), ("White mode (7500 K)", 245), ("Reserved", 250)]
STROBE = [
    fn("Closed", "Shutter1", 0, (0, 0), [("Closed", 0)]),
    fn("Open", "Shutter1", 6, (1, 1), [("Open", 6)]),
    fn("Strobe", "Shutter1Strobe", 11, (0, 20), [("Strobe slow to fast", 11)]),
    fn("Strobe slow open", "Shutter1StrobePulseOpen", 132, (0, 20), [("Strobe fast close, slow open", 132)]),
    fn("Strobe slow close", "Shutter1StrobePulseClose", 168, (0, 20), [("Strobe slow close, fast open", 168)]),
    fn("Pulse", "Shutter1StrobePulse", 204, (0, 20), [("Pulse strobe slow to fast", 204)]),
    fn("Random", "Shutter1StrobeRandom", 240, (0, 20), [("Random strobe slow to fast", 240)]),
    fn("Open 2", "Shutter1", 251, (1, 1), [("Open", 251)])]
COLS = {"R": "Red", "G": "Green", "B": "Blue", "GY": "Lime"}
PIXELS = [f"Pixel {i}" for i in range(1, 25)]


def mix(geo, cols, n=1):
    return [(geo, f"ColorAdd_{c}", [fn(COLS[c], f"ColorAdd_{c}")], n, 0) for c in cols]


def dimmer(geo, n):
    return [(geo, "Dimmer", [fn("Dimmer", "Dimmer")], n, 0), (geo, "Shutter1", STROBE, 1, 255)]


def presets(geo):
    return [(geo, "Color1", [fn("Color presets", "Color1", sets=COLORS)], 1, 0),
            (geo, "CTC", [fn("No function", "CTC", 0, (9000, 9000), [("No function", 0)]),
                          fn("CTC", "CTC", 2, (9000, 2700), [("9000 K to 2700 K", 2)])], 1, 0)]


def channels(root, fine):
    """(geometry, attribute, functions, bytes, default) in DMX order. `fine` = 16-bit dimmers and main colours."""
    n = 2 if fine else 1
    out = [(f"Yoke{root}", "Pan", [fn("Pan", "Pan", phys=(-270, 270))], 2, 32768),
           (f"Head{root}", "Tilt", [fn("Tilt", "Tilt", phys=(-135, 135))], 2, 32768),
           (f"Base{root}", "PositionMSpeed", [fn("P/T speed fast to slow", "PositionMSpeed")], 1, 0)]
    out += dimmer(f"Main{root}", n) + mix(f"Main{root}", ("R", "G", "B", "GY"), n) + presets(f"Main{root}")
    out += [(f"Head{root}", "Zoom", [fn("Zoom wide to narrow", "Zoom", phys=(WIDE, NARROW))], 1, 0)]
    if root:
        out += dimmer("Ring Master", n) + sum((mix(p, "RGB") for p in PIXELS), [])
    else:
        out += dimmer("Ring", n) + mix("Ring", "RGB") + presets("Ring")
        out += [("Ring", "Effects1", [fn("Pattern", "Effects1", sets=PATTERNS)], 1, 0),
                ("Ring", "Effects2", [fn("LED macro", "Effects2", sets=MACROS)], 1, 0),
                ("Ring", "Effects2Rate", [fn("LED macro speed", "Effects2Rate", sets=[
                    ("Fast to slow", 0), ("Stop", 128), ("Slow to fast", 129)])], 1, 0),
                ("Ring", "Effects2Fade", [fn("LED macro delay fast to slow", "Effects2Fade")], 1, 0),
                ("Ring", "Color2", [fn("Background color", "Color2", sets=COLORS)], 1, 0),
                ("Ring", "Effects2Adjust1", [fn("Background dimmer", "Effects2Adjust1")], 1, 0)]
    return out + [(f"Base{root}", "Control1", [fn("Control", "Control1", sets=CONTROL)], 1, 0)]


P = " Pixel"
MODES = [("28CH", "", "Main light and ring, 8-bit dimmers and colours, ring patterns and macros", channels("", False)),
         ("34CH", "", "Main light and ring, 16-bit dimmers and main colours, ring patterns and macros", channels("", True)),
         ("95CH", P, "Main light and 24 ring pixels, 16-bit dimmers and main colours", channels(P, True))]
for name, _, _, chans in MODES:
    assert sum(c[3] for c in chans) == int(name[:2]), name

ATTRS = {  # name: (pretty, feature, activation group, physical unit)
    "Pan": ("P", "Position.PanTilt", "PanTilt", "Angle"),
    "Tilt": ("T", "Position.PanTilt", "PanTilt", "Angle"),
    "PositionMSpeed": ("Pos MSpeed", "Control.Control", None, "Time"),
    "Zoom": ("Zoom", "Focus.Focus", None, "Angle"),
    "Dimmer": ("Dim", "Dimmer.Dimmer", None, "LuminousIntensity"),
    "Shutter1": ("Sh1", "Beam.Beam", None, None),
    "Shutter1Strobe": ("Strobe1", "Beam.Beam", None, "Frequency"),
    "Shutter1StrobePulse": ("Pulse1", "Beam.Beam", None, "Frequency"),
    "Shutter1StrobePulseOpen": ("Pulse Open1", "Beam.Beam", None, "Frequency"),
    "Shutter1StrobePulseClose": ("Pulse Close1", "Beam.Beam", None, "Frequency"),
    "Shutter1StrobeRandom": ("Random1", "Beam.Beam", None, "Frequency"),
    "ColorAdd_R": ("R", "Color.RGB", "ColorRGB", "ColorComponent"),
    "ColorAdd_G": ("G", "Color.RGB", "ColorRGB", "ColorComponent"),
    "ColorAdd_B": ("B", "Color.RGB", "ColorRGB", "ColorComponent"),
    "ColorAdd_GY": ("Lime", "Color.RGB", "ColorRGB", "ColorComponent"),
    "Color1": ("Color", "Color.Color", None, None),
    "Color2": ("BG Color", "Color.Color", None, None),
    "CTC": ("CTC", "Color.Color", None, "Temperature"),
    "Effects1": ("Pattern", "Control.Control", None, None),
    "Effects2": ("Macro", "Control.Control", None, None),
    "Effects2Rate": ("Macro Speed", "Control.Control", None, None),
    "Effects2Fade": ("Macro Delay", "Control.Control", None, None),
    "Effects2Adjust1": ("BG Dim", "Control.Control", None, None),
    "Control1": ("Ctrl1", "Control.Control", None, None),
}
FEATURES = {"Dimmer": ["Dimmer"], "Position": ["PanTilt"], "Color": ["Color", "RGB"],
            "Beam": ["Beam"], "Focus": ["Focus"], "Control": ["Control"]}

x = []
w = x.append
w('<?xml version="1.0" encoding="UTF-8" standalone="no" ?>')
w('<GDTF DataVersion="1.2">')
desc = ("Showtec Phantom 180 WashFX (40002), 180 W RGBL wash with zoom and 24 RGB ring pixels. Built from the Showtec "
        "user manual V1.0, all three modes (28, 34, 95 CH). Unofficial, made for Pult, not from Showtec or Highlite.")
w(f'  <FixtureType CanHaveChildren="Yes" Description={q(desc)} FixtureTypeID="{FT_ID}" LongName="Phantom 180 WashFX" '
  f'Manufacturer="Showtec" Name="Phantom 180 WashFX" RefFT="" ShortName="Ph180WashFX" Thumbnail="">')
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
w('      <Properties><OperatingTemperature High="40.000000" Low="-10.000000"/><Weight Value="10.000000"/>'
  '<PowerConsumption Connector="PowerIn" PowerFactor="0.900000" Value="275.000000" VoltageHigh="240.000000" VoltageLow="100.000000" FrequencyHigh="60.000000" FrequencyLow="50.000000"/></Properties>')
w('    </PhysicalDescriptions>')
w('    <Models>')
for name, (l, d, h) in (("Base", BASE), ("Yoke", YOKE), ("Head", HEAD)):
    w(f'      <Model File="" Height="{h:.6f}" Length="{l:.6f}" Name="{name}" PrimitiveType="{name}" Width="{d:.6f}"/>')
w('    </Models>')


def beam(name, kind, radius, angle, field, lumens, watts, position):
    return (f'<Beam BeamAngle="{angle:.6f}" BeamRadius="{radius:.6f}" BeamType="{kind}" ColorRenderingIndex="80" '
            f'ColorTemperature="6500.000000" FieldAngle="{field:.6f}" LampType="LED" LuminousFlux="{lumens:.6f}" '
            f'Name={q(name)} PowerConsumption="{watts:.6f}" Position="{position}" '
            f'RectangleRatio="1.777700" ThrowRatio="1.000000"/>')


w('    <Geometries>')
for root in ("", P):
    w(f'      <Geometry Model="Base" Name="Base{root}" Position="{pos()}">')
    w(f'        <Axis Model="Yoke" Name="Yoke{root}" Position="{pos(z=-BASE[2])}">')
    w(f'          <Axis Model="Head" Name="Head{root}" Position="{pos(z=TILT_AXIS + BASE[2])}">')
    w('            ' + beam(f"Main{root}", "Wash", MAIN_RADIUS, WIDE, 33.3, LUMENS, 180, pos(z=LENS_Z)))
    w(f'            <Geometry Name="Ring{" Master" if root else ""}" Position="{pos()}"' + ("/>" if root else ">"))
    for i, name in enumerate(PIXELS, start=1):
        # Names must be unique in the file.
        w('              ' + beam(name if root else f"Ring LED {i}", "Glow", PIXEL_RADIUS, 120, 120, 10, 1,
                                  pos(*pixel_xy(i), LENS_Z)))
    if not root:
        w('            </Geometry>')
    w('          </Axis>')
    w('        </Axis>')
    w('      </Geometry>')
w('    </Geometries>')
w('    <DMXModes>')
for mname, root, mdesc, chans in MODES:
    w(f'      <DMXMode Description={q(mdesc)} Geometry="Base{root}" Name={q(mname)}>')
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
    if root:
        w('        <Relations>')
        for name in PIXELS:
            for c in "RGB":
                for by in ("Dimmer", "Shutter1"):
                    w(f'          <Relation Follower="{name}_ColorAdd_{c}.ColorAdd_{c}.{COLS[c]}" '
                      f'Master="Ring Master_{by}" Name="{name} {COLS[c]} {by}" Type="Multiply"/>')
        w('        </Relations>')
    else:
        w('        <Relations/>')
    w('        <FTMacros/>')
    w('      </DMXMode>')
w('    </DMXModes>')
w('    <Revisions>')
w('      <Revision Date="2026-12-29T12:00:00" ModifiedBy="Pult" Text="Built from the Showtec Phantom 180 WashFX user manual V1.0" UserID="0"/>')
w('    </Revisions>')
w('    <FTPresets/>')
w('    <Protocols/>')
w('  </FixtureType>')
w('</GDTF>')

xml = "\n".join(x) + "\n"
with zipfile.ZipFile(OUT, "w", zipfile.ZIP_DEFLATED) as z:
    info = zipfile.ZipInfo("description.xml", date_time=DATE)
    info.compress_type = zipfile.ZIP_DEFLATED
    z.writestr(info, xml)
print("wrote", OUT, len(xml), "bytes xml")
