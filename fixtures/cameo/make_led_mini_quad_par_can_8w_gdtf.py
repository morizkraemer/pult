"""Builds Cameo@LED_Mini_Quad_PAR_Can_8W.gdtf (GDTF 1.2) for Pult's fixture library.

Usage: python3 make_led_mini_quad_par_can_8w_gdtf.py <out.gdtf>

Cameo LED Studio Mini PAR, 7 x 8 W RGBW (CLPSTMINIQ8W, white housing
CLPSTMINIQ8WWH; sold as "LED Mini Quad PAR Can 8 W"). Built from Cameo's user
manual (EN/DE/FR/ES/IT/PL): modes 2 CH, 3 CH1, 3 CH2, 4 CH, 7 CH. The 15
colour macros need device revision 2 or higher. Beam 25 deg, 59 W, 2.0 kg.
"""
import sys, zipfile
from xml.sax.saxutils import quoteattr as q

OUT = sys.argv[1]
FT_ID = "5B1E7C42-9D3A-4E8F-A2B6-1F4C8D0E6A93"

COLOURS = ["Red", "Green", "Blue", "White", "Yellow", "Cyan", "Magenta", "Pink", "Bright Green",
           "Lavender", "Pale Pink", "Amber", "Bright Magenta", "Pale Cyan", "Warm White"]
# Colour macro channel of 3 CH1 / 7 CH: 0-4 off (7 CH: RGBW mix from ch 3-6),
# 5-80 the 15 colours in 5-value steps, then jump / fade / sound.
def program_channel(zero_name):
    # 5-10 Red, then 11-15, 16-20 ... 76-80 Warm White
    sets = [(zero_name, 0), ("Red", 5)] + [(c, 11 + 5 * (i - 1)) for i, c in enumerate(COLOURS) if i >= 1]
    return [
        dict(name="Colour macro", attr="ColorMacro1", frm=0, sets=sets),
        dict(name="Colour jump slow to fast", attr="ColorMacro1Rate", frm=81, phys=(0, 1)),
        dict(name="Colour fade slow to fast", attr="ColorMacro1Rate", frm=151, phys=(0, 1)),
        dict(name="Sound control (mic sensitivity)", attr="Effects1", frm=221, phys=(0, 1)),
    ]

# 2 CH, channel 2: 15 colours, 17 values each (manual's order and names).
TWO_CH_COLOURS = ["Red", "Green", "Blue", "White", "Orange", "Cyan", "Lavender", "Pink", "Bright Green",
                  "Magenta", "Pale Pink", "Amber", "Bright Magenta", "Pale Cyan", "Warm White"]
TWO_CH = [dict(name="Colour", attr="ColorMacro1", frm=0,
               sets=[(c, 17 * i) for i, c in enumerate(TWO_CH_COLOURS)])]

def simple(name, attr, unit_to=1):
    return [dict(name=name, attr=attr, frm=0, phys=(0, unit_to))]

DIM = ("Dimmer", simple("Dimmer", "Dimmer"))
STROBE = ("Shutter1", [dict(name="Open", attr="Shutter1", frm=0, sets=[("Open", 0)]),
                       dict(name="Strobe slow to fast", attr="Shutter1Strobe", frm=1, phys=(0, 20))])
R = ("ColorAdd_R", simple("Red", "ColorAdd_R"))
G = ("ColorAdd_G", simple("Green", "ColorAdd_G"))
B = ("ColorAdd_B", simple("Blue", "ColorAdd_B"))
W = ("ColorAdd_W", simple("White", "ColorAdd_W"))

MODES = [
    ("7 CH", "Dimmer, strobe, RGBW, colour macros / programs", [DIM, STROBE, R, G, B, W, ("ColorMacro1", program_channel("RGBW mix from ch 3-6"))]),
    ("4 CH", "RGBW", [R, G, B, W]),
    ("3 CH2", "RGB", [R, G, B]),
    ("3 CH1", "Dimmer, strobe, colour macros / programs", [DIM, STROBE, ("ColorMacro1", program_channel("Blackout"))]),
    ("2 CH", "Dimmer and colour", [DIM, ("ColorMacro1", TWO_CH)]),
]

ATTRS = {
    "Dimmer": ("Dim", "Dimmer.Dimmer", None, "LuminousIntensity"),
    "ColorAdd_R": ("R", "Color.RGB", "ColorRGB", "ColorComponent"),
    "ColorAdd_G": ("G", "Color.RGB", "ColorRGB", "ColorComponent"),
    "ColorAdd_B": ("B", "Color.RGB", "ColorRGB", "ColorComponent"),
    "ColorAdd_W": ("W", "Color.RGB", "ColorRGB", "ColorComponent"),
    "ColorMacro1": ("Color Macro1", "Color.Color", None, None),
    "ColorMacro1Rate": ("Color Macro1 Rate", "Color.Color", None, None),
    "Effects1": ("FX1", "Control.Control", None, None),
    "Shutter1": ("Sh1", "Beam.Beam", None, None),
    "Shutter1Strobe": ("Strobe1", "Beam.Beam", None, "Frequency"),
}
FEATURES = {"Dimmer": ["Dimmer"], "Color": ["RGB", "Color"], "Beam": ["Beam"], "Control": ["Control"]}

x = []
w = x.append
w('<?xml version="1.0" encoding="UTF-8" standalone="no" ?>')
w('<GDTF DataVersion="1.2">')
w(f'  <FixtureType CanHaveChildren="Yes" Description={q("Cameo LED Studio Mini PAR 7 x 8 W RGBW (CLPSTMINIQ8W). Built from the Cameo user manual, all five modes. Unofficial, made for Pult, not from Cameo.")} '
  f'FixtureTypeID="{FT_ID}" LongName="LED Mini Quad PAR Can 8 W" Manufacturer="Cameo" Name="LED Mini Quad PAR Can 8 W" RefFT="" ShortName="Mini PAR Q8W" Thumbnail="">')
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
w('      <Properties><OperatingTemperature High="40.000000" Low="0.000000"/><Weight Value="2.000000"/>'
  '<PowerConsumption Connector="PowerIn" PowerFactor="0.900000" Value="59.000000" VoltageHigh="250.000000" VoltageLow="100.000000" FrequencyHigh="60.000000" FrequencyLow="50.000000"/></Properties>')
w('    </PhysicalDescriptions>')
w('    <Models><Model Height="0.183000" Length="0.186000" Name="Body" PrimitiveType="Cylinder" Width="0.168000"/></Models>')
w('    <Geometries>')
w('      <Geometry Model="Body" Name="Body" Position="{1,0,0,0}{0,1,0,0}{0,0,1,0}{0,0,0,1}">')
w('        <Beam BeamAngle="25.000000" BeamRadius="0.070000" BeamType="Wash" ColorRenderingIndex="80" ColorTemperature="6500.000000" FieldAngle="30.000000" '
  'LampType="LED" LuminousFlux="1500.000000" Name="Beam" PowerConsumption="56.000000" Position="{1,0,0,0}{0,1,0,0}{0,0,1,-0.090000}{0,0,0,1}" RectangleRatio="1.777700" ThrowRatio="1.000000"/>')
w('      </Geometry>')
w('    </Geometries>')
w('    <DMXModes>')
for mname, desc, chans in MODES:
    w(f'      <DMXMode Geometry="Body" Name={q(mname)} Description={q(desc)}>')
    w('        <DMXChannels>')
    for i, (attr, funcs) in enumerate(chans, start=1):
        geo = "Beam"
        w(f'          <DMXChannel DMXBreak="1" Geometry="{geo}" Highlight="None" InitialFunction={q(f"{geo}_{attr}.{attr}.{funcs[0]["name"]}")} Offset="{i}">')
        w(f'            <LogicalChannel Attribute="{attr}" DMXChangeTimeLimit="0.000000" Master="None" MibFade="0.000000" Snap="No">')
        for f in funcs:
            pf, pt = f.get("phys", (0, 1))
            w(f'              <ChannelFunction Attribute="{f["attr"]}" CustomName="" DMXFrom="{f["frm"]}/1" Default="{f["frm"]}/1" Max="{pt:.6f}" Min="{pf:.6f}" Name={q(f["name"])} OriginalAttribute="" PhysicalFrom="{pf:.6f}" PhysicalTo="{pt:.6f}" RealAcceleration="0.000000" RealFade="0.000000">')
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
w('      <Revision Date="2026-12-09T13:50:00" ModifiedBy="Pult" Text="Built from the Cameo CLPSTMINIQ8W user manual" UserID="0"/>')
w('    </Revisions>')
w('    <FTPresets/>')
w('    <Protocols/>')
w('  </FixtureType>')
w('</GDTF>')

xml = "\n".join(x) + "\n"
with zipfile.ZipFile(OUT, "w", zipfile.ZIP_DEFLATED) as z:
    info = zipfile.ZipInfo("description.xml", date_time=(2026, 12, 9, 13, 50, 0))
    info.compress_type = zipfile.ZIP_DEFLATED
    z.writestr(info, xml)
print("wrote", OUT, len(xml), "bytes xml")
