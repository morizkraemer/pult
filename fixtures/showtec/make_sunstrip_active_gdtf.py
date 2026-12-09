"""Builds Showtec@Sunstrip_Active.gdtf (GDTF 1.2) for Pult's fixture library.

Usage: python3 make_sunstrip_active_gdtf.py <out.gdtf>

The Sunstrip Active is a 1 m bar with ten 75 W halogen lamps. This file has
the one mode Pult uses, "10 Channel": channel n dims lamp n. Every lamp is its
own geometry (Lamp1 ... Lamp10), so consoles and visualisers see ten cells
(Pult: 301.1 ... 301.10). Written by hand to match Pult's bundled type
(crates/pult-core/fixtures/showtec-sunstrip-active.json); the other modes of
the real fixture are not in it yet.
"""
import sys, zipfile

OUT = sys.argv[1]
FT_ID = "3C9A5E71-8B2D-4F06-A1C4-7D2E9B5F3A20"
LAMPS = 10
LENGTH = 1.0      # m, bar length
PITCH = 0.095     # m, lamp spacing

x = []
w = x.append
w('<?xml version="1.0" encoding="UTF-8" standalone="no" ?>')
w('<GDTF DataVersion="1.2">')
w('  <FixtureType CanHaveChildren="Yes" Description="Showtec Sunstrip Active, 1 m bar with 10 x 75 W halogen lamps. 10 Channel mode only: one dimmer per lamp. Unofficial, made for Pult, not from Showtec." '
  f'FixtureTypeID="{FT_ID}" LongName="Sunstrip Active" Manufacturer="Showtec" Name="Sunstrip Active" RefFT="" ShortName="Sunstrip" Thumbnail="">')
w('    <AttributeDefinitions>')
w('      <ActivationGroups/>')
w('      <FeatureGroups>')
w('        <FeatureGroup Name="Dimmer" Pretty="Dimmer"><Feature Name="Dimmer"/></FeatureGroup>')
w('      </FeatureGroups>')
w('      <Attributes>')
w('        <Attribute Feature="Dimmer.Dimmer" Name="Dimmer" Pretty="Dim" PhysicalUnit="LuminousIntensity"/>')
w('      </Attributes>')
w('    </AttributeDefinitions>')
w('    <Wheels/>')
w('    <PhysicalDescriptions>')
w('      <Emitters/><Filters/><ColorSpace Mode="sRGB"/><DMXProfiles/><CRIs/>')
w('      <Properties><OperatingTemperature High="40.000000" Low="0.000000"/><Weight Value="5.000000"/>'
  '<PowerConsumption Connector="PowerIn" PowerFactor="1.000000" Value="750.000000" VoltageHigh="240.000000" VoltageLow="230.000000" FrequencyHigh="60.000000" FrequencyLow="50.000000"/></Properties>')
w('    </PhysicalDescriptions>')
w('    <Models>')
w(f'      <Model Height="0.120000" Length="{LENGTH:.6f}" Name="Body" PrimitiveType="Cube" Width="0.100000"/>')
w('      <Model Height="0.010000" Length="0.070000" Name="Lamp" PrimitiveType="Cylinder" Width="0.070000"/>')
w('    </Models>')
w('    <Geometries>')
w('      <Geometry Model="Body" Name="Body" Position="{1,0,0,0}{0,1,0,0}{0,0,1,0}{0,0,0,1}">')
for i in range(1, LAMPS + 1):
    px = (i - (LAMPS + 1) / 2) * PITCH
    w(f'        <Beam BeamAngle="36.000000" BeamRadius="0.035000" BeamType="Wash" ColorRenderingIndex="100" ColorTemperature="2900.000000" '
      f'FieldAngle="40.000000" LampType="Tungsten" LuminousFlux="1200.000000" Model="Lamp" Name="Lamp{i}" PowerConsumption="75.000000" '
      f'Position="{{1,0,0,{px:.6f}}}{{0,1,0,0}}{{0,0,1,-0.060000}}{{0,0,0,1}}" RectangleRatio="1.777700" ThrowRatio="1.000000"/>')
w('      </Geometry>')
w('    </Geometries>')
w('    <DMXModes>')
w('      <DMXMode Geometry="Body" Name="10 Channel" Description="One dimmer per lamp">')
w('        <DMXChannels>')
for i in range(1, LAMPS + 1):
    geo = f"Lamp{i}"
    w(f'          <DMXChannel DMXBreak="1" Geometry="{geo}" Highlight="255/1" InitialFunction="{geo}_Dimmer.Dimmer.Dimmer" Offset="{i}">')
    w('            <LogicalChannel Attribute="Dimmer" DMXChangeTimeLimit="0.000000" Master="None" MibFade="0.000000" Snap="No">')
    w('              <ChannelFunction Attribute="Dimmer" CustomName="" DMXFrom="0/1" Default="0/1" Max="1.000000" Min="0.000000" Name="Dimmer" '
      'OriginalAttribute="" PhysicalFrom="0.000000" PhysicalTo="1.000000" RealAcceleration="0.000000" RealFade="0.000000"/>')
    w('            </LogicalChannel>')
    w('          </DMXChannel>')
w('        </DMXChannels>')
w('        <Relations/>')
w('        <FTMacros/>')
w('      </DMXMode>')
w('    </DMXModes>')
w('    <Revisions>')
w('      <Revision Date="2026-12-09T13:00:00" ModifiedBy="Pult" Text="10 Channel mode, from Pult\'s hand-made type" UserID="0"/>')
w('    </Revisions>')
w('    <FTPresets/>')
w('    <Protocols/>')
w('  </FixtureType>')
w('</GDTF>')

xml = "\n".join(x) + "\n"
with zipfile.ZipFile(OUT, "w", zipfile.ZIP_DEFLATED) as z:
    # Fixed timestamp so rebuilding gives the same bytes.
    info = zipfile.ZipInfo("description.xml", date_time=(2026, 12, 9, 13, 0, 0))
    info.compress_type = zipfile.ZIP_DEFLATED
    z.writestr(info, xml)
print("wrote", OUT, len(xml), "bytes xml")
