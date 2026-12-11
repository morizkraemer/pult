"""Builds Generic@Mirror_Ball_Motor_1ch.gdtf (GDTF 1.2) for Pult's fixture library.

Usage: python3 make_mirror_ball_motor_1ch_gdtf.py <out.gdtf>

Generic DMX mirror ball motor with one channel, the way most of them work
(Stairville MBM40D, Eurolite MD-3030 and similar): 128 (50 %) = stop,
below = turn one way, above = the other way, faster the further from 128.
The default is 128, so the ball stands still when it is patched or cleared.
Not made from one manual: check direction and the stop point on your motor.
"""
import sys, zipfile
from xml.sax.saxutils import quoteattr as q

OUT = sys.argv[1]
FT_ID = "8C3F2A71-4B6E-4D19-9E57-2A0D6C1B7F34"
ATTR = "PanRotate"  # GDTF: continuous rotation around the vertical axis
DEFAULT = 128

# (name, DMX from, physical from, physical to, channel sets)
FUNCS = [
    ("Rotate CCW fast to slow", 0, -1, 0, [("CCW fast", 0), ("CCW medium", 64), ("CCW slow", 112)]),
    ("Stop", 128, 0, 0, [("Stop", 128)]),
    ("Rotate CW slow to fast", 129, 0, 1, [("CW slow", 129), ("CW medium", 192), ("CW fast", 255)]),
]

x = []
w = x.append
w('<?xml version="1.0" encoding="UTF-8" standalone="no" ?>')
w('<GDTF DataVersion="1.2">')
w(f'  <FixtureType CanHaveChildren="Yes" Description={q("Generic 1-channel DMX mirror ball motor: 0-127 turn one way (fast to slow), 128 stop, 129-255 the other way (slow to fast). Default 128 = stop. Unofficial, made for Pult.")} '
  f'FixtureTypeID="{FT_ID}" LongName="Mirror Ball Motor 1ch" Manufacturer="Generic" Name="Mirror Ball Motor 1ch" RefFT="" ShortName="MBall Motor" Thumbnail="">')
w('    <AttributeDefinitions>')
w('      <ActivationGroups/>')
w('      <FeatureGroups><FeatureGroup Name="Position" Pretty="Position"><Feature Name="PanTilt"/></FeatureGroup></FeatureGroups>')
w('      <Attributes>')
w(f'        <Attribute Feature="Position.PanTilt" Name="{ATTR}" Pretty="P Rotate" PhysicalUnit="AngularSpeed"/>')
w('      </Attributes>')
w('    </AttributeDefinitions>')
w('    <Wheels/>')
w('    <PhysicalDescriptions>')
w('      <Emitters/><Filters/><ColorSpace Mode="sRGB"/><DMXProfiles/><CRIs/>')
w('      <Properties><Weight Value="1.000000"/></Properties>')
w('    </PhysicalDescriptions>')
w('    <Models>')
w('      <Model Height="0.100000" Length="0.120000" Name="Body" PrimitiveType="Cylinder" Width="0.120000"/>')
w('      <Model Height="0.300000" Length="0.300000" Name="Ball" PrimitiveType="Sphere" Width="0.300000"/>')
w('    </Models>')
w('    <Geometries>')
w('      <Geometry Model="Body" Name="Body" Position="{1,0,0,0}{0,1,0,0}{0,0,1,0}{0,0,0,1}">')
w('        <Axis Model="Ball" Name="Ball" Position="{1,0,0,0}{0,1,0,0}{0,0,1,-0.250000}{0,0,0,1}"/>')
w('      </Geometry>')
w('    </Geometries>')
w('    <DMXModes>')
w('      <DMXMode Geometry="Body" Name="1 CH" Description="Rotation: 0 CCW fast, 128 stop, 255 CW fast">')
w('        <DMXChannels>')
w(f'          <DMXChannel DMXBreak="1" Geometry="Ball" Highlight="None" InitialFunction="Ball_{ATTR}.{ATTR}.Stop" Offset="1">')
w(f'            <LogicalChannel Attribute="{ATTR}" DMXChangeTimeLimit="0.000000" Master="None" MibFade="0.000000" Snap="No">')
for name, frm, pf, pt, sets in FUNCS:
    d = DEFAULT if name == "Stop" else frm
    w(f'              <ChannelFunction Attribute="{ATTR}" CustomName="" DMXFrom="{frm}/1" Default="{d}/1" Max="{pt:.6f}" Min="{pf:.6f}" Name={q(name)} OriginalAttribute="" PhysicalFrom="{pf:.6f}" PhysicalTo="{pt:.6f}" RealAcceleration="0.000000" RealFade="0.000000">')
    for nm, v in sets:
        w(f'                <ChannelSet DMXFrom="{v}/1" Name={q(nm)}/>')
    w('              </ChannelFunction>')
w('            </LogicalChannel>')
w('          </DMXChannel>')
w('        </DMXChannels>')
w('        <Relations/>')
w('        <FTMacros/>')
w('      </DMXMode>')
w('    </DMXModes>')
w('    <Revisions>')
w('      <Revision Date="2026-12-11T18:00:00" ModifiedBy="Pult" Text="Generic 1-channel mirror ball motor, 128 = stop" UserID="0"/>')
w('    </Revisions>')
w('    <FTPresets/>')
w('    <Protocols/>')
w('  </FixtureType>')
w('</GDTF>')

xml = "\n".join(x) + "\n"
with zipfile.ZipFile(OUT, "w", zipfile.ZIP_DEFLATED) as z:
    info = zipfile.ZipInfo("description.xml", date_time=(2026, 12, 11, 18, 0, 0))
    info.compress_type = zipfile.ZIP_DEFLATED
    z.writestr(info, xml)
print("wrote", OUT, len(xml), "bytes xml")
