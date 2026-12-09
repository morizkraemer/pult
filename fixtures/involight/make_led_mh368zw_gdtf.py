"""Builds Involight@LED_MH368ZW.gdtf (GDTF 1.2) for Pult's fixture library.

Usage: python3 make_led_mh368zw_gdtf.py <out.gdtf>

Source: Involight LED MH368ZW user manual (Bedienungsanleitung / User manual,
status 01/2020, order no. A-000000-02564), DMX protocol: one 14-channel mode.
36 x 8 W RGBW LEDs, zoom 18-55 deg, pan 540 deg, tilt 270 deg.
"""
import sys, zipfile
from xml.sax.saxutils import quoteattr as q

OUT = sys.argv[1]
FT_ID = "8E4B2C19-7A3D-4F5E-B612-5C9D0E7A4B38"
WHITE = "0.312700,0.329000,100.000000"


def d(v, n=1):
    return f"{v}/{n}"


# Channel 11, colour macros (manual's RGBW per range; arrows = rising/falling
# across the range). Only active while channel 12 is 51-90.
COLOR_MACROS = [
    ("No function", 0), ("Red > Yellow", 1), ("Yellow > Green", 21), ("Green > Cyan", 41),
    ("Cyan > Blue", 61), ("Blue > Magenta", 81), ("Magenta > Red", 101), ("Red > Pink white", 121),
    ("Pink white > Blue", 141), ("Full RGBW", 161), ("All off", 171),
    ("Warm 1 (R242 G204 B5 W227)", 201), ("Warm 2 (R242 G215 B5 W227)", 206),
    ("Tint 1 (R255 G255 B50 W255)", 211), ("Tint 2 (R255 G255 B90 W255)", 216),
    ("Tint 3 (R255 G255 B118 W255)", 221), ("Tint 4 (R255 G255 B132 W255)", 226),
    ("Tint 5 (R255 G255 B151 W255)", 231), ("Tint 6 (R255 G255 B171 W255)", 236),
    ("Tint 7 (R255 G255 B185 W255)", 241), ("Tint 8 (R255 G255 B197 W255)", 246),
    ("Tint 9 (R255 G255 B234 W255)", 251),
]

# (offset, geometry, attribute, default, functions)
# function = dict(name, attr, frm, phys=(from, to), sets=[(name, dmx_from)])
channels = [
    ("1,13", "Yoke", "Pan", d(32768, 2), [dict(name="Pan", attr="Pan", frm=d(0, 2), phys=(-270, 270))]),
    ("2,14", "Head", "Tilt", d(32768, 2), [dict(name="Tilt", attr="Tilt", frm=d(0, 2), phys=(-135, 135))]),
    ("3", "Base", "PositionMSpeed", d(0), [dict(name="P/T speed fast to slow", attr="PositionMSpeed", frm=d(0))]),
    ("4", "Beam", "Dimmer", d(0), [dict(name="Dimmer", attr="Dimmer", frm=d(0), phys=(0, 1))]),
    ("5", "Beam", "ColorAdd_R", d(0), [dict(name="Red", attr="ColorAdd_R", frm=d(0), phys=(0, 1))]),
    ("6", "Beam", "ColorAdd_G", d(0), [dict(name="Green", attr="ColorAdd_G", frm=d(0), phys=(0, 1))]),
    ("7", "Beam", "ColorAdd_B", d(0), [dict(name="Blue", attr="ColorAdd_B", frm=d(0), phys=(0, 1))]),
    ("8", "Beam", "ColorAdd_W", d(0), [dict(name="White", attr="ColorAdd_W", frm=d(0), phys=(0, 1))]),
    # "Optical zoom, from large to small"
    ("9", "Beam", "Zoom", d(0), [dict(name="Zoom wide to narrow", attr="Zoom", frm=d(0), phys=(55, 18))]),
    # Manual: 0 "no strobe (shutter closed)", 1-255 strobe slow to fast. It
    # has no other open value, so we read 0 as steady light (no strobe).
    # Still to check on the real fixture.
    ("10", "Beam", "Shutter1", d(0), [
        dict(name="No strobe", attr="Shutter1", frm=d(0), sets=[("Open (no strobe)", 0)]),
        dict(name="Strobe slow to fast", attr="Shutter1Strobe", frm=d(1), phys=(1, 20))]),
    ("11", "Beam", "ColorMacro1", d(0), [
        dict(name="Colour macro (speed for ch 12 at 91-210)", attr="ColorMacro1", frm=d(0), sets=COLOR_MACROS)]),
    ("12", "Beam", "Effects1", d(0), [
        dict(name="Effects", attr="Effects1", frm=d(0), sets=[
            ("No function", 0),
            ("Stepless dimming on (menu Fader Delay ON)", 1),
            ("Stepless dimming off", 26),
            ("Colour macro from ch 11", 51),
            ("Pulse colour change, speed ch 11", 91),
            ("Colour change, speed ch 11", 131),
            ("Colour fade, speed ch 11", 171),
            ("Auto programs", 211)])]),
]

ATTRS = {  # name: (pretty, feature, activation group, physical unit)
    "Pan": ("P", "Position.PanTilt", "PanTilt", "Angle"),
    "Tilt": ("T", "Position.PanTilt", "PanTilt", "Angle"),
    "PositionMSpeed": ("Pos MSpeed", "Control.Speed", None, "Time"),
    "Dimmer": ("Dim", "Dimmer.Dimmer", None, "LuminousIntensity"),
    "ColorAdd_R": ("R", "Color.RGB", "ColorRGB", "ColorComponent"),
    "ColorAdd_G": ("G", "Color.RGB", "ColorRGB", "ColorComponent"),
    "ColorAdd_B": ("B", "Color.RGB", "ColorRGB", "ColorComponent"),
    "ColorAdd_W": ("W", "Color.RGB", "ColorRGB", "ColorComponent"),
    "ColorMacro1": ("Color Macro1", "Color.Color", None, None),
    "Zoom": ("Zoom", "Focus.Focus", None, "Angle"),
    "Shutter1": ("Sh1", "Beam.Beam", None, None),
    "Shutter1Strobe": ("Strobe1", "Beam.Beam", None, "Frequency"),
    "Effects1": ("FX1", "Control.Control", None, None),
}
FEATURES = {"Dimmer": ["Dimmer"], "Position": ["PanTilt"], "Color": ["RGB", "Color"],
            "Beam": ["Beam"], "Focus": ["Focus"], "Control": ["Control", "Speed"]}

x = []
w = x.append
w('<?xml version="1.0" encoding="UTF-8" standalone="no" ?>')
w('<GDTF DataVersion="1.2">')
w(f'  <FixtureType CanHaveChildren="Yes" Description={q("Involight LED MH368ZW, LED moving head wash, 36 x 8 W RGBW, zoom 18-55 deg. Built from the Involight user manual (status 01/2020), one 14-channel mode. Unofficial, made for Pult, not from Involight.")} '
  f'FixtureTypeID="{FT_ID}" LongName="LED MH368ZW" Manufacturer="Involight" Name="LED MH368ZW" RefFT="" ShortName="MH368ZW" Thumbnail="">')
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
w('      <Properties><OperatingTemperature High="40.000000" Low="0.000000"/><Weight Value="9.500000"/>'
  '<PowerConsumption Connector="PowerIn" PowerFactor="0.900000" Value="380.000000" VoltageHigh="240.000000" VoltageLow="100.000000" FrequencyHigh="60.000000" FrequencyLow="50.000000"/></Properties>')
w('    </PhysicalDescriptions>')
# Rough boxes from the manual's 420 x 300 x 400 mm.
w('    <Models>')
w('      <Model Height="0.120000" Length="0.420000" Name="Base" PrimitiveType="Base" Width="0.300000"/>')
w('      <Model Height="0.250000" Length="0.380000" Name="Yoke" PrimitiveType="Yoke" Width="0.200000"/>')
w('      <Model Height="0.240000" Length="0.300000" Name="Head" PrimitiveType="Head" Width="0.300000"/>')
w('    </Models>')
w('    <Geometries>')
w('      <Geometry Model="Base" Name="Base" Position="{1,0,0,0}{0,1,0,0}{0,0,1,0}{0,0,0,1}">')
w('        <Axis Model="Yoke" Name="Yoke" Position="{1,0,0,0}{0,1,0,0}{0,0,1,-0.120000}{0,0,0,1}">')
w('          <Axis Model="Head" Name="Head" Position="{1,0,0,0}{0,1,0,0}{0,0,1,-0.160000}{0,0,0,1}">')
w('            <Beam BeamAngle="18.000000" BeamRadius="0.120000" BeamType="Wash" ColorRenderingIndex="80" ColorTemperature="6500.000000" '
  'FieldAngle="22.000000" LampType="LED" LuminousFlux="6000.000000" Name="Beam" PowerConsumption="300.000000" '
  'Position="{1,0,0,0}{0,1,0,0}{0,0,1,-0.120000}{0,0,0,1}" RectangleRatio="1.777700" ThrowRatio="1.000000"/>')
w('          </Axis>')
w('        </Axis>')
w('      </Geometry>')
w('    </Geometries>')
w('    <DMXModes>')
w('      <DMXMode Geometry="Base" Name="14 Channel" Description="The only DMX mode (14 channels)">')
w('        <DMXChannels>')
for offset, geo, attr, default, funcs in channels:
    first = funcs[0]["name"]
    w(f'          <DMXChannel DMXBreak="1" Geometry="{geo}" Highlight="None" InitialFunction={q(geo + "_" + attr + "." + attr + "." + first)} Offset="{offset}">')
    w(f'            <LogicalChannel Attribute="{attr}" DMXChangeTimeLimit="0.000000" Master="None" MibFade="0.000000" Snap="No">')
    nbytes = 2 if "," in offset else 1
    for i, f in enumerate(funcs):
        pf, pt = f.get("phys", (0, 1))
        dflt = default if i == 0 else f["frm"]
        w(f'              <ChannelFunction Attribute="{f["attr"]}" CustomName="" DMXFrom="{f["frm"]}" Default="{dflt}" Max="{pt:.6f}" Min="{pf:.6f}" Name={q(f["name"])} OriginalAttribute="" PhysicalFrom="{pf:.6f}" PhysicalTo="{pt:.6f}" RealAcceleration="0.000000" RealFade="0.000000">')
        for nm, frm in f.get("sets", []):
            w(f'                <ChannelSet DMXFrom="{frm}/{nbytes}" Name={q(nm)}/>')
        w('              </ChannelFunction>')
    w('            </LogicalChannel>')
    w('          </DMXChannel>')
w('        </DMXChannels>')
w('        <Relations/>')
w('        <FTMacros/>')
w('      </DMXMode>')
w('    </DMXModes>')
w('    <Revisions>')
w('      <Revision Date="2026-12-09T13:30:00" ModifiedBy="Pult" Text="Built from the Involight LED MH368ZW user manual, status 01/2020" UserID="0"/>')
w('    </Revisions>')
w('    <FTPresets/>')
w('    <Protocols/>')
w('  </FixtureType>')
w('</GDTF>')

xml = "\n".join(x) + "\n"
with zipfile.ZipFile(OUT, "w", zipfile.ZIP_DEFLATED) as z:
    info = zipfile.ZipInfo("description.xml", date_time=(2026, 12, 9, 13, 30, 0))
    info.compress_type = zipfile.ZIP_DEFLATED
    z.writestr(info, xml)
print("wrote", OUT, len(xml), "bytes xml")
