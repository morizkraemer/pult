"""Builds Eurolite@LED_TMH-W375_Matrix.gdtf (GDTF 1.2) for Pult's fixture library.

Usage: python3 make_led_tmh_w375_matrix_gdtf.py <out.gdtf>

Eurolite LED TMH-W375 Matrix Moving Head Wash Zoom, item no. 51785931: 25 x 15 W
RGBW in a 5 x 5 matrix, pan 540 deg, tilt 215 deg, motorised zoom. Built from
Eurolite's user manual 00163254 version 1.0 (DE/EN), modes 11, 22, 109 and 122
channels (tables on pages 37-40, LED numbering on page 36).

Geometry: two top-level geometries, so each mode gets the cells it really has:
  Base         11 / 22 CH, one beam
  Base Matrix  109 / 122 CH, 25 pixels (LED 1-5 = first row). The 122 CH
               mode's overall RGBW sits on the head, so it stays on the main
               fixture and is not a cell.
"""
import sys, zipfile
from xml.sax.saxutils import quoteattr as q

OUT = sys.argv[1]
FT_ID = "4D1F0C52-86B7-4E0B-9A63-7C2E51B0D375"
DATE = (2026, 12, 28, 23, 50, 0)

# Whole fixture 0.303 x 0.235 x 0.416 m (W x D x H, manual). The split into
# base, yoke and head is estimated. GDTF frame: hangs from Z = 0, light goes -Z.
HEAD = (0.235, 0.235, 0.180)
PITCH = 0.041             # LED spacing, estimated from the drawing
LENS_Z = -HEAD[2] / 2 - 0.002
# Light output: the maker gives lux only. 20,729 lx at 1 m, 26 deg half peak
# (zoom wide, all colours) works out at about 5,000 lm.
LUMENS = 5000
# Half-peak angles. Eurolite's "2-42 deg" mixes half peak (2-26) and 1/10 peak (8-42).
WIDE, NARROW = 26, 2


def pos(x=0.0, y=0.0, z=0.0):
    return f"{{1,0,0,{x:.6f}}}{{0,1,0,{y:.6f}}}{{0,0,1,{z:.6f}}}{{0,0,0,1}}"


def beam(name, radius, lumens, watts, x=0.0, y=0.0, model=""):
    return (f'<Beam BeamAngle="{WIDE:.6f}" BeamRadius="{radius:.6f}" BeamType="Wash" ColorRenderingIndex="80" '
            f'ColorTemperature="6500.000000" FieldAngle="42.000000" LampType="LED" LuminousFlux="{lumens:.6f}" '
            f'{model}Name={q(name)} PowerConsumption="{watts:.6f}" Position="{pos(x, y, LENS_Z)}" '
            f'RectangleRatio="1.777700" ThrowRatio="1.000000"/>')


def led_xy(i):
    """LED 1..25, row by row. The drawing shows the front of a standing
    fixture; seen from the front, left is +X and up is +Y in the GDTF frame."""
    row, col = divmod(i - 1, 5)
    return (2 - col) * PITCH, (2 - row) * PITCH


# ---- channel functions -------------------------------------------------------
def fn(name, attr, frm=0, phys=(0, 1), sets=()):
    return dict(name=name, attr=attr, frm=frm, phys=phys, sets=sets)


def static_name(n):
    if n <= 10:
        return f"Digit {n % 10}"
    if n <= 36:
        return f"Letter {chr(ord('A') + n - 11)}"
    return f"Pattern {n}"


STATIC = [("No function", 0)] + [(static_name(n), n) for n in range(1, 256)]
# Three DMX values per macro, the last one (84) has four: 252-255.
ANIMATED = [("No function", 0)] + [(f"Macro {n}", 3 * n) for n in range(1, 85)]
STROBE = [fn("Open", "Shutter1", sets=[("No function (open)", 0)])] + [
    fn(f"Strobe effect {k} slow to fast", "Shutter1Strobe", frm, (0.5, 17), [(f"Strobe {k}", frm)])
    for k, frm in ((1, 11), (2, 41), (3, 71), (4, 101), (5, 128))]
COLS = {"R": "Red", "G": "Green", "B": "Blue", "W": "White"}


# A mode is a list of (geometry, attribute, functions, bytes, default).
def move(root, fine):
    n = 2 if fine else 1
    mid = 32768 if fine else 128
    return [
        (f"Yoke{root}", "Pan", [fn("Pan", "Pan", phys=(-270, 270))], n, mid),
        (f"Head{root}", "Tilt", [fn("Tilt", "Tilt", phys=(-107.5, 107.5))], n, mid),
        # "P/T speed, increasing": 255 = fastest, so that is the default.
        (f"Base{root}", "PositionMSpeed", [fn("P/T speed slow to fast", "PositionMSpeed")], 1, 255),
        # The manual's menu text says "from big to small".
        (f"Head{root}", "Zoom", [fn("Zoom wide to narrow", "Zoom", phys=(WIDE, NARROW))], 1, 0),
        (f"Head{root}", "Dimmer", [fn("Master dimmer", "Dimmer")], 1, 0),
        (f"Head{root}", "Shutter1", STROBE, 1, 0),
    ]


def rgbw(geo):
    return [(geo, f"ColorAdd_{c}", [fn(n, f"ColorAdd_{c}")], 1, 0) for c, n in COLS.items()]


def macros(root):
    head = f"Head{root}"
    return [
        (head, "Effects1Fade", [fn("Macro fade", "Effects1Fade", sets=[("No fade", 0), ("Fade", 128)])], 1, 0),
        (head, "Effects1", [fn("Static macros", "Effects1", sets=STATIC)], 1, 0),
        (head, "Effects2", [fn("Animated macros", "Effects2", sets=ANIMATED)], 1, 0),
        (head, "Effects3", [fn("Animated macros to sound", "Effects3", sets=ANIMATED)], 1, 0),
        (head, "Effects2Rate", [fn("Animated macro direction and speed", "Effects2Rate", sets=[
            ("Forward, fast to slow", 0), ("Backward, slow to fast", 128)])], 1, 0),
    ] + [(head, f"Effects1Adjust{k}", [fn(f"Background {n.lower()}", f"Effects1Adjust{k}")], 1, 0)
         for k, n in enumerate(COLS.values(), start=1)]


def reset(root):
    return [(f"Base{root}", "Control1", [
        fn("No function", "Control1", sets=[("No function", 0)]),
        fn("Reset", "FixtureGlobalReset", 250, sets=[("Reset (5 s)", 250)])], 1, 0)]


M = " Matrix"
PIXELS = sum((rgbw(f"LED {i}") for i in range(1, 26)), [])
MODES = [
    ("11 CH", "", "RGBW, 8-bit pan/tilt", move("", False) + rgbw("Head") + reset("")),
    ("22 CH", "", "RGBW, 16-bit pan/tilt, static and animated macros with background colour",
     move("", True) + rgbw("Head") + macros("") + reset("")),
    ("109 CH", M, "RGBW per LED (25 cells), 16-bit pan/tilt", move(M, True) + PIXELS + reset(M)),
    ("122 CH", M, "RGBW overall and per LED (25 cells), 16-bit pan/tilt, macros with background colour",
     move(M, True) + rgbw(f"Head{M}") + macros(M) + PIXELS + reset(M)),
]
for name, _, _, chans in MODES:
    assert sum(c[3] for c in chans) == int(name.split()[0]), name

ATTRS = {  # name: (pretty, feature, activation group, physical unit)
    "Pan": ("P", "Position.PanTilt", "PanTilt", "Angle"),
    "Tilt": ("T", "Position.PanTilt", "PanTilt", "Angle"),
    "PositionMSpeed": ("Pos MSpeed", "Control.Control", None, "Time"),
    "Zoom": ("Zoom", "Focus.Focus", None, "Angle"),
    "Dimmer": ("Dim", "Dimmer.Dimmer", None, "LuminousIntensity"),
    "Shutter1": ("Sh1", "Beam.Beam", None, None),
    "Shutter1Strobe": ("Strobe1", "Beam.Beam", None, "Frequency"),
    "ColorAdd_R": ("R", "Color.RGB", "ColorRGB", "ColorComponent"),
    "ColorAdd_G": ("G", "Color.RGB", "ColorRGB", "ColorComponent"),
    "ColorAdd_B": ("B", "Color.RGB", "ColorRGB", "ColorComponent"),
    "ColorAdd_W": ("W", "Color.RGB", "ColorRGB", "ColorComponent"),
    "Effects1": ("FX1", "Control.Control", None, None),
    "Effects1Fade": ("FX1 Fade", "Control.Control", None, None),
    "Effects1Adjust1": ("BG Red", "Control.Control", None, None),
    "Effects1Adjust2": ("BG Green", "Control.Control", None, None),
    "Effects1Adjust3": ("BG Blue", "Control.Control", None, None),
    "Effects1Adjust4": ("BG White", "Control.Control", None, None),
    "Effects2": ("FX2", "Control.Control", None, None),
    "Effects2Rate": ("FX2 Rate", "Control.Control", None, None),
    "Effects3": ("FX3 Sound", "Control.Control", None, None),
    "Control1": ("Ctrl1", "Control.Control", None, None),
    "FixtureGlobalReset": ("Reset", "Control.Control", None, None),
}
FEATURES = {"Dimmer": ["Dimmer"], "Position": ["PanTilt"], "Color": ["RGB"],
            "Beam": ["Beam"], "Focus": ["Focus"], "Control": ["Control"]}

x = []
w = x.append
w('<?xml version="1.0" encoding="UTF-8" standalone="no" ?>')
w('<GDTF DataVersion="1.2">')
desc = ("Eurolite LED TMH-W375 Matrix Moving Head Wash Zoom (51785931), 25 x 15 W RGBW, 5 x 5 matrix. Built from the "
        "Eurolite manual 00163254 v1.0, all four modes (11, 22, 109, 122 CH). Unofficial, made for Pult, not from Eurolite.")
w(f'  <FixtureType CanHaveChildren="Yes" Description={q(desc)} FixtureTypeID="{FT_ID}" LongName="LED TMH-W375 Matrix" '
  f'Manufacturer="Eurolite" Name="LED TMH-W375 Matrix" RefFT="" ShortName="TMH-W375" Thumbnail="">')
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
w('      <Properties><OperatingTemperature High="40.000000" Low="0.000000"/><Weight Value="10.000000"/>'
  '<PowerConsumption Connector="PowerIn" PowerFactor="0.900000" Value="350.000000" VoltageHigh="240.000000" VoltageLow="100.000000" FrequencyHigh="60.000000" FrequencyLow="50.000000"/></Properties>')
w('    </PhysicalDescriptions>')
w('    <Models>')
for name, prim, (l, d, h) in (("Base", "Base", (0.235, 0.235, 0.110)), ("Yoke", "Yoke", (0.303, 0.110, 0.240)),
                              ("Head", "Head", HEAD), ("Pixel", "Cube", (0.036, 0.036, 0.004))):
    w(f'      <Model Height="{h:.6f}" Length="{l:.6f}" Name="{name}" PrimitiveType="{prim}" Width="{d:.6f}"/>')
w('    </Models>')
w('    <Geometries>')
for root in ("", M):
    w(f'      <Geometry Model="Base" Name="Base{root}" Position="{pos()}">')
    w(f'        <Axis Model="Yoke" Name="Yoke{root}" Position="{pos(z=-0.110)}">')
    w(f'          <Axis Model="Head" Name="Head{root}" Position="{pos(z=-0.180)}">')
    if root:
        for i in range(1, 26):
            w('            ' + beam(f"LED {i}", 0.018, LUMENS / 25, 14, *led_xy(i), model='Model="Pixel" '))
    else:
        w('            ' + beam("Beam", 0.105, LUMENS, 350))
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
        w(f'          <DMXChannel DMXBreak="1" Geometry={q(geo)} Highlight="None" '
          f'InitialFunction={q(f"{geo}_{attr}.{attr}.{funcs[0]['name']}")} Offset="{offset}">')
        w(f'            <LogicalChannel Attribute="{attr}" DMXChangeTimeLimit="0.000000" Master="None" MibFade="0.000000" Snap="No">')
        for i, f in enumerate(funcs):
            pf, pt = f["phys"]
            w(f'              <ChannelFunction Attribute="{f["attr"]}" CustomName="" DMXFrom="{f["frm"]}/{n}" Default="{default if i == 0 else f["frm"]}/{n}" '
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
w('      <Revision Date="2026-12-28T23:50:00" ModifiedBy="Pult" Text="Built from the Eurolite manual 00163254 v1.0 (item 51785931)" UserID="0"/>')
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
