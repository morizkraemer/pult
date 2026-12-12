"""Builds Eurolite@LED_PIX-16_QCL_Bar.gdtf (GDTF 1.2) for Pult's fixture library.

Usage: python3 make_led_pix_16_qcl_bar_gdtf.py <out.gdtf>

Eurolite LED PIX-16 QCL Bar, item no. 51930356 (the current model: 16 x 4 W
RGBW COB, 1.08 m, 2.3 kg, IR remote). Built from Eurolite's user manual
00147781 version 1.0 (DE/EN), modes 3, 4, 11, 21-1, 21-2 and 64 channels;
cross-checked with QLC+'s "Eurolite LED PIX-16 QCL Bar" definition.

Not for the older PIX-16 QCL Bar 51930414 (16 x 8 W QCL, 7 kg, modes
4/6/7/11/19/64/67): different protocol.

Geometry: one top-level geometry per mode family, so each mode gets the cells
it really has (Pult: repeated attributes on sibling geometries become cells):
  Bar         3 / 4 / 11 CH, all 16 LEDs together
  Bar 21-1    four segments of neighbouring LEDs (1-4, 5-8, 9-12, 13-16)
  Bar 21-2    four interleaved segments (1/5/9/13, 2/6/10/14, ...)
  Bar 64      16 pixels
"""
import sys, zipfile
from xml.sax.saxutils import quoteattr as q

OUT = sys.argv[1]
FT_ID = "93A88E77-526D-41A8-B89D-A0ACF39DC7EE"
DATE = (2026, 12, 12, 18, 50, 0)

# Size (m), GDTF frame: X = length, Y = depth, Z = up. Hangs from Z = 0, light goes down (-Z).
BODY = (1.08, 0.065, 0.085)
PITCH = 0.0625            # 16 LEDs over 1.0 m (guess: manual has no drawing)
PIXEL = (0.045, 0.045, 0.004)
LED_Z = -BODY[2] / 2 - 0.002   # just below the body, relative to the body centre

def led_x(i):  # i = 1..16, LED 1 at -X (guess)
    return (i - 8.5) * PITCH

def pos(x=0.0, y=0.0, z=0.0):
    return f"{{1,0,0,{x:.6f}}}{{0,1,0,{y:.6f}}}{{0,0,1,{z:.6f}}}{{0,0,0,1}}"

def beam(name, i, z):
    return (f'<Beam BeamAngle="15.000000" BeamRadius="0.020000" BeamType="Wash" ColorRenderingIndex="80" '
            f'ColorTemperature="6500.000000" FieldAngle="30.000000" LampType="LED" LuminousFlux="90.000000" '
            f'Model="Pixel" Name={q(name)} PowerConsumption="4.000000" Position="{pos(led_x(i), 0, z)}" '
            f'RectangleRatio="1.777700" ThrowRatio="1.000000"/>')

# ---- channel functions -------------------------------------------------------
def simple(name, attr, phys=(0, 1)):
    return [dict(name=name, attr=attr, frm=0, phys=phys)]

DIM = ("Dimmer", simple("Master dimmer", "Dimmer"))
STROBE = ("Shutter1", [
    dict(name="Open", attr="Shutter1", frm=0, sets=[("No function (open)", 0)]),
    dict(name="Strobe slow to fast", attr="Shutter1Strobe", frm=9, phys=(1, 18)),
])
COLS = {"R": "Red", "G": "Green", "B": "Blue", "W": "White"}

EFFECTS = [dict(name="Colour effects", attr="Effects1", frm=0, phys=(0, 0),
                sets=[("No function", 0)] + [(f"Effect {k}", 8 + 12 * (k - 1)) for k in range(1, 21)])]
BACKGROUND = [dict(name="Background colour", attr="ColorMacro1", frm=0, phys=(0, 0), sets=[
    ("No function", 0), ("Red", 8), ("Green", 27), ("Blue", 46), ("White", 65), ("Red + green", 84),
    ("Red + blue", 103), ("Red + white", 122), ("Green + blue", 141), ("Green + white", 160),
    ("Blue + white", 179), ("Red + green + blue", 198), ("Red + green + white", 217),
    ("Red + blue + white", 236), ("Green + blue + white", 255)])]
ELEVEN = [
    ("Bar", *DIM), ("Bar", *STROBE),
    ("Bar", "ColorAdd_R", simple("Red", "ColorAdd_R")), ("Bar", "ColorAdd_G", simple("Green", "ColorAdd_G")),
    ("Bar", "ColorAdd_B", simple("Blue", "ColorAdd_B")), ("Bar", "ColorAdd_W", simple("White", "ColorAdd_W")),
    ("Bar", "Effects1", EFFECTS),
    ("Bar", "Effects1Rate", simple("Effect speed slow to fast", "Effects1Rate")),
    ("Bar", "ColorMacro1", BACKGROUND),
    ("Bar", "Effects1Adjust1", simple("Background brightness, bright to dark", "Effects1Adjust1")),
    ("Bar", "Effects1Adjust2", [dict(name="Run direction", attr="Effects1Adjust2", frm=0, phys=(0, 0),
                                     sets=[("Forwards", 0), ("Backwards", 128)])]),
]

def rgbw(geo):
    return [(geo, f"ColorAdd_{c}", simple(n, f"ColorAdd_{c}")) for c, n in COLS.items()]

def twenty_one(root, segs):
    chans = []
    for s in segs:
        chans += rgbw(s)
    chans += [(root, *DIM), (root, *STROBE),
              (root, "Effects1", [dict(name="Internal programs", attr="Effects1", frm=0, phys=(0, 0),
                                       sets=[("No function", 0)] + [(f"Effect {k}", 8 + 12 * (k - 1)) for k in range(1, 21)])]),
              (root, "Effects1Rate", simple("Program speed / mic sensitivity", "Effects1Rate")),
              (root, "Control1", [dict(name="Program mode", attr="Control1", frm=0, phys=(0, 0),
                                       sets=[("Auto program", 0), ("Sound controlled program", 128)])])]
    return chans

SEG1 = [f"Segment {s}" for s in range(1, 5)]
SEG2 = [f"Group {s}" for s in range(1, 5)]
MODES = [
    ("3 CH", "Bar", "RGB, all LEDs", [("Bar", f"ColorAdd_{c}", simple(COLS[c], f"ColorAdd_{c}")) for c in "RGB"]),
    ("4 CH", "Bar", "RGBW, all LEDs", rgbw("Bar")),
    ("11 CH", "Bar", "Dimmer, strobe, RGBW, colour effects with speed, background colour, brightness and direction", ELEVEN),
    ("21-1 CH", "Bar 21-1", "RGBW per segment of 4 neighbouring LEDs (1-4, 5-8, 9-12, 13-16), dimmer, strobe, programs",
     twenty_one("Bar 21-1", SEG1)),
    ("21-2 CH", "Bar 21-2", "RGBW per interleaved group (LEDs 1/5/9/13, 2/6/10/14, 3/7/11/15, 4/8/12/16), dimmer, strobe, programs",
     twenty_one("Bar 21-2", SEG2)),
    ("64 CH", "Bar 64", "RGBW per LED, 16 pixels", sum((rgbw(f"Pixel {i}") for i in range(1, 17)), [])),
]

ATTRS = {
    "Dimmer": ("Dim", "Dimmer.Dimmer", None, "LuminousIntensity"),
    "ColorAdd_R": ("R", "Color.RGB", "ColorRGB", "ColorComponent"),
    "ColorAdd_G": ("G", "Color.RGB", "ColorRGB", "ColorComponent"),
    "ColorAdd_B": ("B", "Color.RGB", "ColorRGB", "ColorComponent"),
    "ColorAdd_W": ("W", "Color.RGB", "ColorRGB", "ColorComponent"),
    "ColorMacro1": ("Color Macro1", "Color.Color", None, None),
    "Shutter1": ("Sh1", "Beam.Beam", None, None),
    "Shutter1Strobe": ("Strobe1", "Beam.Beam", None, "Frequency"),
    "Effects1": ("FX1", "Control.Control", None, None),
    "Effects1Rate": ("FX1 Rate", "Control.Control", None, None),
    "Effects1Adjust1": ("FX1 Adjust1", "Control.Control", None, None),
    "Effects1Adjust2": ("FX1 Adjust2", "Control.Control", None, None),
    "Control1": ("Ctrl1", "Control.Control", None, None),
}
FEATURES = {"Dimmer": ["Dimmer"], "Color": ["RGB", "Color"], "Beam": ["Beam"], "Control": ["Control"]}

x = []
w = x.append
w('<?xml version="1.0" encoding="UTF-8" standalone="no" ?>')
w('<GDTF DataVersion="1.2">')
desc = ("Eurolite LED PIX-16 QCL Bar (51930356), 16 x 4 W RGBW COB, 1.08 m. Built from the Eurolite manual "
        "00147781 v1.0, all six modes (3, 4, 11, 21-1, 21-2, 64 CH). Unofficial, made for Pult, not from Eurolite.")
w(f'  <FixtureType CanHaveChildren="Yes" Description={q(desc)} FixtureTypeID="{FT_ID}" LongName="LED PIX-16 QCL Bar" '
  f'Manufacturer="Eurolite" Name="LED PIX-16 QCL Bar" RefFT="" ShortName="PIX-16 QCL" Thumbnail="">')
w('    <AttributeDefinitions>')
w('      <ActivationGroups><ActivationGroup Name="ColorRGB"/></ActivationGroups>')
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
w('      <Properties><OperatingTemperature High="40.000000" Low="0.000000"/><Weight Value="2.300000"/>'
  '<PowerConsumption Connector="PowerIn" PowerFactor="0.900000" Value="70.000000" VoltageHigh="240.000000" VoltageLow="100.000000" FrequencyHigh="60.000000" FrequencyLow="50.000000"/></Properties>')
w('    </PhysicalDescriptions>')
w('    <Models>')
w(f'      <Model Height="{BODY[2]:.6f}" Length="{BODY[0]:.6f}" Name="Body" PrimitiveType="Cube" Width="{BODY[1]:.6f}"/>')
w(f'      <Model Height="{PIXEL[2]:.6f}" Length="{PIXEL[0]:.6f}" Name="Pixel" PrimitiveType="Cube" Width="{PIXEL[1]:.6f}"/>')
w('    </Models>')
w('    <Geometries>')
body_pos = pos(0, 0, -BODY[2] / 2)
# Bar: all LEDs as beams of the body.
w(f'      <Geometry Model="Body" Name="Bar" Position="{body_pos}">')
for i in range(1, 17):
    w('        ' + beam(f"LED {i}", i, LED_Z))
w('      </Geometry>')
# 21-1 / 21-2: segment geometries (no model) holding their LEDs.
for root, segs, members, tag in (
        ("Bar 21-1", SEG1, lambda s: range(4 * s - 3, 4 * s + 1), "S"),
        ("Bar 21-2", SEG2, lambda s: range(s, 17, 4), "G")):
    w(f'      <Geometry Model="Body" Name={q(root)} Position="{body_pos}">')
    for s, seg in enumerate(segs, start=1):
        w(f'        <Geometry Name={q(seg)} Position="{pos()}">')
        for i in members(s):
            w('          ' + beam(f"{tag}{s} LED {i}", i, LED_Z))
        w('        </Geometry>')
    w('      </Geometry>')
w(f'      <Geometry Model="Body" Name="Bar 64" Position="{body_pos}">')
for i in range(1, 17):
    w('        ' + beam(f"Pixel {i}", i, LED_Z))
w('      </Geometry>')
w('    </Geometries>')
w('    <DMXModes>')
for mname, root, mdesc, chans in MODES:
    w(f'      <DMXMode Description={q(mdesc)} Geometry={q(root)} Name={q(mname)}>')
    w('        <DMXChannels>')
    for off, (geo, attr, funcs) in enumerate(chans, start=1):
        w(f'          <DMXChannel DMXBreak="1" Geometry={q(geo)} Highlight="None" '
          f'InitialFunction={q(f"{geo}_{attr}.{attr}.{funcs[0]['name']}")} Offset="{off}">')
        w(f'            <LogicalChannel Attribute="{attr}" DMXChangeTimeLimit="0.000000" Master="None" MibFade="0.000000" Snap="No">')
        for f in funcs:
            pf, pt = f.get("phys", (0, 1))
            w(f'              <ChannelFunction Attribute="{f["attr"]}" CustomName="" DMXFrom="{f["frm"]}/1" Default="{f["frm"]}/1" '
              f'Max="{pt:.6f}" Min="{pf:.6f}" Name={q(f["name"])} OriginalAttribute="" PhysicalFrom="{pf:.6f}" '
              f'PhysicalTo="{pt:.6f}" RealAcceleration="0.000000" RealFade="0.000000">')
            for nm, frm in f.get("sets", []):
                w(f'                <ChannelSet DMXFrom="{frm}/1" Name={q(nm)}/>')
            w('              </ChannelFunction>')
        w('            </LogicalChannel>')
        w('          </DMXChannel>')
    w('        </DMXChannels>')
    w('        <Relations/>')
    w('        <FTMacros/>')
    w('      </DMXMode>')
w('    </DMXModes>')
w('    <Revisions>')
w('      <Revision Date="2026-12-12T18:00:00" ModifiedBy="Pult" Text="Built from the Eurolite manual 00147781 v1.0 (item 51930356)" UserID="0"/>')
w('      <Revision Date="2026-12-12T18:50:00" ModifiedBy="Pult" Text="Rev 2: light output 90 lm per LED (was 200, far too bright)" UserID="0"/>')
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
