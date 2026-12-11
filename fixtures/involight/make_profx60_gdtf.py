"""Builds Involight@ProFX60.gdtf (GDTF 1.2) for Pult's fixture library.

Usage: python3 make_profx60_gdtf.py <out.gdtf>

Source: Involight ProFX60 Bedienungsanleitung (status 09/2017, Destilan
Deutschland GmbH), part 4 "Die DMX-Belegung": modes M1 18CH and M2 16CH.
LED moving head spot/beam/flower, one 60 W RGBW COB, zoom 2.5-35 deg,
pan 540 deg or endless, tilt 255 deg or endless, 8-facet rotating prism,
rotating kaleidoscope prism, frost. 145 W, 8.4 kg, 176 x 262 x 386 mm.

18CH and 16CH are the same protocol, 16CH just has no pan/tilt fine.
"""
import sys, zipfile
from xml.sax.saxutils import quoteattr as q

OUT = sys.argv[1]
FT_ID = "45262310-63A1-47BE-9D84-3CB04DF09164"
WHITE = "0.312700,0.329000,100.000000"

# A channel: (key, geometry, logical attribute, default DMX (8 bit), functions)
# function = dict(name, attr, frm (8 bit), phys=(from, to), sets=[(name, dmx_from)])
# Each function runs up to the next one's frm - 1, like the manual's table.


def endless(axis):
    # Manual: 0-127 no function, 128-189 forward with falling speed,
    # 190-193 stop, 194-255 reverse with rising speed. Pan/tilt position
    # channels work only while this is 0-127.
    a = f"{axis}Rotate"
    return [
        dict(name=f"Off ({axis.lower()} position)", attr=a, frm=0, phys=(0, 0), sets=[("Off", 0)]),
        dict(name="Forward fast to slow", attr=a, frm=128, phys=(1, 0)),
        dict(name="Stop", attr=a, frm=190, phys=(0, 0), sets=[("Stop", 190)]),
        dict(name="Reverse slow to fast", attr=a, frm=194, phys=(0, -1)),
    ]


PAN = ("Pan", "Yoke", "Pan", 128, [dict(name="Pan", attr="Pan", frm=0, phys=(-270, 270))])
TILT = ("Tilt", "Head", "Tilt", 128, [dict(name="Tilt", attr="Tilt", frm=0, phys=(-127.5, 127.5))])
PAN_ROT = ("PanRotate", "Yoke", "PanRotate", 0, endless("Pan"))
TILT_ROT = ("TiltRotate", "Head", "TiltRotate", 0, endless("Tilt"))
R = ("R", "Beam", "ColorAdd_R", 0, [dict(name="Red", attr="ColorAdd_R", frm=0, phys=(0, 1))])
G = ("G", "Beam", "ColorAdd_G", 0, [dict(name="Green", attr="ColorAdd_G", frm=0, phys=(0, 1))])
B = ("B", "Beam", "ColorAdd_B", 0, [dict(name="Blue", attr="ColorAdd_B", frm=0, phys=(0, 1))])
W = ("W", "Beam", "ColorAdd_W", 0, [dict(name="White", attr="ColorAdd_W", frm=0, phys=(0, 1))])
# Manual: 0-31 closed, 32-63 open, 64-95 strobe, 96-127 open, 128-159 pulse,
# 160-191 open, 192-223 random strobe, 224-255 open. Default 32 = open, so
# the fixture gives light without anyone touching the shutter.
SHUTTER = ("Shutter", "Beam", "Shutter1", 32, [
    dict(name="Closed", attr="Shutter1", frm=0, sets=[("Closed", 0)]),
    dict(name="Open", attr="Shutter1", frm=32, sets=[("Open", 32)]),
    dict(name="Strobe slow to fast", attr="Shutter1Strobe", frm=64, phys=(1, 25)),
    dict(name="Open 2", attr="Shutter1", frm=96, sets=[("Open", 96)]),
    dict(name="Pulse slow to fast", attr="Shutter1StrobePulse", frm=128, phys=(1, 25)),
    dict(name="Open 3", attr="Shutter1", frm=160, sets=[("Open", 160)]),
    dict(name="Random strobe slow to fast", attr="Shutter1StrobeRandom", frm=192, phys=(1, 25)),
    dict(name="Open 4", attr="Shutter1", frm=224, sets=[("Open", 224)]),
])
DIM = ("Dimmer", "Beam", "Dimmer", 0, [dict(name="Dimmer", attr="Dimmer", frm=0, phys=(0, 1))])
PRISM1 = ("Prism1", "Beam", "Prism1", 0, [
    dict(name="Prism out", attr="Prism1", frm=0, sets=[("Out", 0)]),
    dict(name="8-facet prism in", attr="Prism1", frm=6, sets=[("In", 6)]),
    dict(name="Rotate forward fast to slow", attr="Prism1PosRotate", frm=128, phys=(1, 0)),
    dict(name="Rotation stop", attr="Prism1PosRotate", frm=190, phys=(0, 0), sets=[("Stop", 190)]),
    dict(name="Rotate reverse slow to fast", attr="Prism1PosRotate", frm=194, phys=(0, -1)),
])
FROST = ("Frost", "Beam", "Frost1", 0, [
    dict(name="Frost off", attr="Frost1", frm=0, phys=(0, 0), sets=[("Off", 0)]),
    dict(name="Frost on", attr="Frost1", frm=200, phys=(1, 1), sets=[("On", 200)]),
])
# Kaleidoscope ("Prisma 2"). The manual lists no "out" range: 0-127 is
# "fixed position 0-360 deg". We read it as an index for the kaleidoscope.
PRISM2 = ("Prism2", "Beam", "Prism2Pos", 0, [
    dict(name="Kaleidoscope position 0-360 deg", attr="Prism2Pos", frm=0, phys=(0, 360)),
    dict(name="Rotate forward fast to slow", attr="Prism2PosRotate", frm=128, phys=(1, 0)),
    dict(name="Rotation stop", attr="Prism2PosRotate", frm=190, phys=(0, 0), sets=[("Stop", 190)]),
    dict(name="Rotate reverse slow to fast", attr="Prism2PosRotate", frm=194, phys=(0, -1)),
])
# Manual: "optical zoom, small" (the end of the line is cut off in the PDF);
# read as narrow to wide.
ZOOM = ("Zoom", "Beam", "Zoom", 0, [dict(name="Zoom narrow to wide", attr="Zoom", frm=0, phys=(2.5, 35))])
PT_SPEED = ("PositionMSpeed", "Base", "PositionMSpeed", 0, [
    dict(name="P/T speed fast to slow", attr="PositionMSpeed", frm=0, phys=(0, 1)),
    dict(name="No function", attr="PositionMSpeed", frm=226, phys=(0, 0), sets=[("No function", 226)]),
])
SPECIAL = ("Control", "Base", "Control1", 0, [
    dict(name="Special functions", attr="Control1", frm=0, sets=[
        ("No function", 0),
        ("Reset all motors (hold 5 s)", 80),
        ("Auto program 1", 100), ("Auto program 2", 120), ("Auto program 3", 140),
        ("Auto program 4", 160), ("Auto program 5", 180), ("Auto program 6", 200),
        ("Auto program 7", 220), ("Auto program 8", 240),
    ]),
])

# (name, description, [(channel, offsets)])
MODES = [
    ("18CH", "M1, 18 channels (16-bit pan and tilt)", [
        (PAN, "1,2"), (TILT, "3,4"), (PAN_ROT, "5"), (TILT_ROT, "6"), (R, "7"), (G, "8"),
        (B, "9"), (W, "10"), (SHUTTER, "11"), (DIM, "12"), (PRISM1, "13"), (FROST, "14"),
        (PRISM2, "15"), (ZOOM, "16"), (PT_SPEED, "17"), (SPECIAL, "18")]),
    ("16CH", "M2, 16 channels (8-bit pan and tilt)", [
        (PAN, "1"), (TILT, "2"), (PAN_ROT, "3"), (TILT_ROT, "4"), (R, "5"), (G, "6"),
        (B, "7"), (W, "8"), (SHUTTER, "9"), (DIM, "10"), (PRISM1, "11"), (FROST, "12"),
        (PRISM2, "13"), (ZOOM, "14"), (PT_SPEED, "15"), (SPECIAL, "16")]),
]

ATTRS = {  # name: (pretty, feature, activation group, physical unit)
    "Pan": ("P", "Position.PanTilt", "PanTilt", "Angle"),
    "Tilt": ("T", "Position.PanTilt", "PanTilt", "Angle"),
    "PanRotate": ("P Rotate", "Position.PanTilt", None, "AngularSpeed"),
    "TiltRotate": ("T Rotate", "Position.PanTilt", None, "AngularSpeed"),
    "PositionMSpeed": ("Pos MSpeed", "Control.Speed", None, "Time"),
    "Dimmer": ("Dim", "Dimmer.Dimmer", None, "LuminousIntensity"),
    "ColorAdd_R": ("R", "Color.RGB", "ColorRGB", "ColorComponent"),
    "ColorAdd_G": ("G", "Color.RGB", "ColorRGB", "ColorComponent"),
    "ColorAdd_B": ("B", "Color.RGB", "ColorRGB", "ColorComponent"),
    "ColorAdd_W": ("W", "Color.RGB", "ColorRGB", "ColorComponent"),
    "Shutter1": ("Sh1", "Beam.Beam", None, None),
    "Shutter1Strobe": ("Strobe1", "Beam.Beam", None, "Frequency"),
    "Shutter1StrobePulse": ("Pulse1", "Beam.Beam", None, "Frequency"),
    "Shutter1StrobeRandom": ("Random1", "Beam.Beam", None, "Frequency"),
    "Prism1": ("Prism1", "Beam.Beam", None, None),
    "Prism1PosRotate": ("Prism1 Rotate", "Beam.Beam", None, "AngularSpeed"),
    "Prism2Pos": ("Prism2 Pos", "Beam.Beam", None, "Angle"),
    "Prism2PosRotate": ("Prism2 Rotate", "Beam.Beam", None, "AngularSpeed"),
    "Frost1": ("Frost1", "Beam.Beam", None, None),
    "Zoom": ("Zoom", "Focus.Focus", None, "Angle"),
    "Control1": ("Ctrl1", "Control.Control", None, None),
}
FEATURES = {"Dimmer": ["Dimmer"], "Position": ["PanTilt"], "Color": ["RGB"],
            "Beam": ["Beam"], "Focus": ["Focus"], "Control": ["Control", "Speed"]}

x = []
w = x.append
w('<?xml version="1.0" encoding="UTF-8" standalone="no" ?>')
w('<GDTF DataVersion="1.2">')
w(f'  <FixtureType CanHaveChildren="Yes" Description={q("Involight ProFX60, LED moving head spot/beam/flower, 60 W RGBW COB, zoom 2.5-35 deg, 8-facet and kaleidoscope prisms, frost, endless pan/tilt. Built from the Involight manual (status 09/2017), modes 18CH and 16CH. Unofficial, made for Pult, not from Involight.")} '
  f'FixtureTypeID="{FT_ID}" LongName="ProFX60" Manufacturer="Involight" Name="ProFX60" RefFT="" ShortName="ProFX60" Thumbnail="">')
w('    <AttributeDefinitions>')
w('      <ActivationGroups>')
for g in sorted({v[2] for v in ATTRS.values() if v[2]}):
    w(f'        <ActivationGroup Name="{g}"/>')
w('      </ActivationGroups>')
w('      <FeatureGroups>')
for fg, fs in FEATURES.items():
    w(f'        <FeatureGroup Name="{fg}" Pretty="{fg}">')
    for f in fs:
        w(f'          <Feature Name="{f}"/>')
    w('        </FeatureGroup>')
w('      </FeatureGroups>')
w('      <Attributes>')
for n, (pretty, feat, ag, unit) in ATTRS.items():
    extra = f' ActivationGroup="{ag}"' if ag else ""
    extra += f' PhysicalUnit="{unit}"' if unit else ' PhysicalUnit="None"'
    w(f'        <Attribute Feature="{feat}" Name="{n}" Pretty={q(pretty)}{extra}/>')
w('      </Attributes>')
w('    </AttributeDefinitions>')
w('    <Wheels/>')
w('    <PhysicalDescriptions>')
w('      <Emitters>')
w('        <Emitter Color="0.700600,0.299300,100.000000" DominantWaveLength="625.000000" Name="Red"/>')
w('        <Emitter Color="0.170200,0.700000,100.000000" DominantWaveLength="525.000000" Name="Green"/>')
w('        <Emitter Color="0.135500,0.039900,100.000000" DominantWaveLength="460.000000" Name="Blue"/>')
w(f'        <Emitter Color="{WHITE}" Name="White"/>')
w('      </Emitters>')
w('      <Filters/><ColorSpace Mode="sRGB"/><DMXProfiles/><CRIs/>')
w('      <Properties><OperatingTemperature High="45.000000" Low="-5.000000"/><Weight Value="8.400000"/>'
  '<PowerConsumption Connector="PowerIn" PowerFactor="0.900000" Value="145.000000" VoltageHigh="240.000000" VoltageLow="90.000000" FrequencyHigh="60.000000" FrequencyLow="50.000000"/></Properties>')
w('    </PhysicalDescriptions>')
# Rough boxes from the manual's 176 x 262 x 386 mm.
w('    <Models>')
w('      <Model Height="0.110000" Length="0.262000" Name="Base" PrimitiveType="Base" Width="0.176000"/>')
w('      <Model Height="0.200000" Length="0.262000" Name="Yoke" PrimitiveType="Yoke" Width="0.140000"/>')
w('      <Model Height="0.200000" Length="0.150000" Name="Head" PrimitiveType="Head" Width="0.150000"/>')
w('    </Models>')
w('    <Geometries>')
w('      <Geometry Model="Base" Name="Base" Position="{1,0,0,0}{0,1,0,0}{0,0,1,0}{0,0,0,1}">')
w('        <Axis Model="Yoke" Name="Yoke" Position="{1,0,0,0}{0,1,0,0}{0,0,1,-0.110000}{0,0,0,1}">')
w('          <Axis Model="Head" Name="Head" Position="{1,0,0,0}{0,1,0,0}{0,0,1,-0.150000}{0,0,0,1}">')
w('            <Beam BeamAngle="2.500000" BeamRadius="0.050000" BeamType="Spot" ColorRenderingIndex="70" ColorTemperature="6500.000000" '
  'FieldAngle="4.000000" LampType="LED" LuminousFlux="2000.000000" Name="Beam" PowerConsumption="60.000000" '
  'Position="{1,0,0,0}{0,1,0,0}{0,0,1,-0.100000}{0,0,0,1}" RectangleRatio="1.777700" ThrowRatio="1.000000"/>')
w('          </Axis>')
w('        </Axis>')
w('      </Geometry>')
w('    </Geometries>')
w('    <DMXModes>')
for mname, mdesc, chans in MODES:
    w(f'      <DMXMode Geometry="Base" Name={q(mname)} Description={q(mdesc)}>')
    w('        <DMXChannels>')
    for (key, geo, attr, default8, funcs), offset in chans:
        nbytes = 2 if "," in offset else 1
        scale = 257 if nbytes == 2 else 1
        initial = [f for f in funcs if f["frm"] <= default8][-1]
        w(f'          <DMXChannel DMXBreak="1" Geometry="{geo}" Highlight="None" InitialFunction={q(geo + "_" + attr + "." + attr + "." + initial["name"])} Offset="{offset}">')
        w(f'            <LogicalChannel Attribute="{attr}" DMXChangeTimeLimit="0.000000" Master="None" MibFade="0.000000" Snap="No">')
        for f in funcs:
            pf, pt = f.get("phys", (0, 1))
            frm = f["frm"] * scale
            dflt = default8 * scale if f is initial else frm
            if attr in ("Pan", "Tilt"):
                dflt = 32768 if nbytes == 2 else 128
            w(f'              <ChannelFunction Attribute="{f["attr"]}" CustomName="" DMXFrom="{frm}/{nbytes}" Default="{dflt}/{nbytes}" Max="{pt:.6f}" Min="{pf:.6f}" Name={q(f["name"])} OriginalAttribute="" PhysicalFrom="{pf:.6f}" PhysicalTo="{pt:.6f}" RealAcceleration="0.000000" RealFade="0.000000">')
            for nm, sfrm in f.get("sets", []):
                w(f'                <ChannelSet DMXFrom="{sfrm * scale}/{nbytes}" Name={q(nm)}/>')
            w('              </ChannelFunction>')
        w('            </LogicalChannel>')
        w('          </DMXChannel>')
    w('        </DMXChannels>')
    w('        <Relations/>')
    w('        <FTMacros/>')
    w('      </DMXMode>')
w('    </DMXModes>')
w('    <Revisions>')
w('      <Revision Date="2026-12-11T17:00:00" ModifiedBy="Pult" Text="Built from the Involight ProFX60 manual, status 09/2017 (18CH and 16CH)" UserID="0"/>')
w('    </Revisions>')
w('    <FTPresets/>')
w('    <Protocols/>')
w('  </FixtureType>')
w('</GDTF>')

xml = "\n".join(x) + "\n"
with zipfile.ZipFile(OUT, "w", zipfile.ZIP_DEFLATED) as z:
    info = zipfile.ZipInfo("description.xml", date_time=(2026, 12, 11, 17, 0, 0))
    info.compress_type = zipfile.ZIP_DEFLATED
    z.writestr(info, xml)
print("wrote", OUT, len(xml), "bytes xml")
