"""Builds the generic LED tube GDTFs (GDTF 1.2) for Pult's fixture library.

Usage: python3 make_led_tube_gdtf.py <out dir>

Writes Generic@LED_Tube_1.5m_RGB_x2.gdtf and Generic@LED_Tube_1.5m_RGBA_x2.gdtf.
A 1.5 m housing with two LED tubes side by side (Moriz, 11 Dec 2026). No
manual: a generic type. Each file has two modes: both tubes together
(3 / 4 channels) and each tube on its own (6 / 8 channels, tubes become
cells .1 and .2 in Pult).
"""
import os, sys, zipfile
from xml.sax.saxutils import quoteattr as q

OUT = sys.argv[1] if len(sys.argv) > 1 else "."

TYPES = [
    # (file, long name, short name, FixtureTypeID, colours)
    ("Generic@LED_Tube_1.5m_RGB_x2.gdtf", "LED Tube 1.5m RGB x2", "Tube RGB x2",
     "8C3F2A61-4D7E-4B9A-9E21-6A5D0C7B3E14", ["R", "G", "B"]),
    ("Generic@LED_Tube_1.5m_RGBA_x2.gdtf", "LED Tube 1.5m RGBA x2", "Tube RGBA x2",
     "2E9B7D45-1C6A-4F3B-8D52-9B0E4A7C6F28", ["R", "G", "B", "A"]),
]
NAMES = {"R": "Red", "G": "Green", "B": "Blue", "A": "Amber"}

# Dimensions (m). GDTF: X = length, Y = width, Z = up; the fixture hangs from Z = 0.
HOUSING = (1.55, 0.16, 0.07)
TUBE = (1.45, 0.032, 0.032)
TUBE_Y = 0.042            # tube centres at +-TUBE_Y
TUBE_Z = -(HOUSING[2] / 2 + TUBE[2] / 2 + 0.004)   # just below the housing, relative to it


def build(long_name, short_name, ft_id, cols):
    n = len(cols)
    x = []
    w = x.append
    w('<?xml version="1.0" encoding="UTF-8" standalone="no" ?>')
    w('<GDTF DataVersion="1.2">')
    desc = (f"Generic 1.5 m housing with two LED tubes ({''.join(cols)}). Modes: both tubes together "
            f"({n} ch) or each tube ({2 * n} ch). Unofficial, made for Pult, no manufacturer manual.")
    w(f'  <FixtureType CanHaveChildren="Yes" Description={q(desc)} FixtureTypeID="{ft_id}" '
      f'LongName={q(long_name)} Manufacturer="Generic" Name={q(long_name)} RefFT="" ShortName={q(short_name)} Thumbnail="">')
    w('    <AttributeDefinitions>')
    w('      <ActivationGroups><ActivationGroup Name="ColorRGB"/></ActivationGroups>')
    w('      <FeatureGroups><FeatureGroup Name="Color" Pretty="Color"><Feature Name="RGB"/></FeatureGroup></FeatureGroups>')
    w('      <Attributes>')
    for c in cols:
        w(f'        <Attribute ActivationGroup="ColorRGB" Feature="Color.RGB" Name="ColorAdd_{c}" Pretty="{c}" PhysicalUnit="ColorComponent"/>')
    w('      </Attributes>')
    w('    </AttributeDefinitions>')
    w('    <Wheels/>')
    w('    <PhysicalDescriptions><Emitters/><Filters/><ColorSpace Mode="sRGB"/><DMXProfiles/><CRIs/></PhysicalDescriptions>')
    w('    <Models>')
    w(f'      <Model Height="{HOUSING[2]:.6f}" Length="{HOUSING[0]:.6f}" Name="Housing" PrimitiveType="Cube" Width="{HOUSING[1]:.6f}"/>')
    w(f'      <Model Height="{TUBE[2]:.6f}" Length="{TUBE[0]:.6f}" Name="Tube" PrimitiveType="Cube" Width="{TUBE[1]:.6f}"/>')
    w('    </Models>')
    w('    <Geometries>')
    w(f'      <Geometry Model="Housing" Name="Housing" Position="{{1,0,0,0}}{{0,1,0,0}}{{0,0,1,{-HOUSING[2] / 2:.6f}}}{{0,0,0,1}}">')
    for i, y in ((1, TUBE_Y), (2, -TUBE_Y)):
        w(f'        <Beam BeamAngle="120.000000" BeamRadius="0.016000" BeamType="Wash" ColorRenderingIndex="80" ColorTemperature="6500.000000" '
          f'FieldAngle="160.000000" LampType="LED" LuminousFlux="600.000000" Model="Tube" Name="Tube {i}" PowerConsumption="18.000000" '
          f'Position="{{1,0,0,0}}{{0,1,0,{y:.6f}}}{{0,0,1,{TUBE_Z:.6f}}}{{0,0,0,1}}" RectangleRatio="1.777700" ThrowRatio="1.000000"/>')
    w('      </Geometry>')
    w('    </Geometries>')
    w('    <DMXModes>')
    modes = [(f"{n} CH", f"Both tubes together: {', '.join(NAMES[c] for c in cols)}", [("Housing", c) for c in cols]),
             (f"{2 * n} CH", f"Each tube: tube 1 {''.join(cols)}, tube 2 {''.join(cols)}",
              [("Tube 1", c) for c in cols] + [("Tube 2", c) for c in cols])]
    for mname, mdesc, chans in modes:
        w(f'      <DMXMode Description={q(mdesc)} Geometry="Housing" Name={q(mname)}>')
        w('        <DMXChannels>')
        for off, (geo, c) in enumerate(chans, start=1):
            attr = f"ColorAdd_{c}"
            w(f'          <DMXChannel DMXBreak="1" Geometry={q(geo)} Highlight="255/1" InitialFunction={q(f"{geo}_{attr}.{attr}.{NAMES[c]}")} Offset="{off}">')
            w(f'            <LogicalChannel Attribute="{attr}" DMXChangeTimeLimit="0.000000" Master="Grand" MibFade="0.000000" Snap="No">')
            w(f'              <ChannelFunction Attribute="{attr}" CustomName="" DMXFrom="0/1" Default="0/1" Max="1.000000" Min="0.000000" '
              f'Name="{NAMES[c]}" OriginalAttribute="" PhysicalFrom="0.000000" PhysicalTo="1.000000" RealAcceleration="0.000000" RealFade="0.000000"/>')
            w('            </LogicalChannel>')
            w('          </DMXChannel>')
        w('        </DMXChannels>')
        w('        <Relations/>')
        w('        <FTMacros/>')
        w('      </DMXMode>')
    w('    </DMXModes>')
    w('    <Revisions>')
    w('      <Revision Date="2026-12-11T23:40:00" ModifiedBy="Pult" Text="Generic LED tube pair in a 1.5 m housing (no manual)" UserID="0"/>')
    w('    </Revisions>')
    w('    <FTPresets/>')
    w('    <Protocols/>')
    w('  </FixtureType>')
    w('</GDTF>')
    return "\n".join(x) + "\n"


for fname, long_name, short_name, ft_id, cols in TYPES:
    xml = build(long_name, short_name, ft_id, cols)
    path = os.path.join(OUT, fname)
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        info = zipfile.ZipInfo("description.xml", date_time=(2026, 12, 11, 23, 40, 0))
        info.compress_type = zipfile.ZIP_DEFLATED
        z.writestr(info, xml)
    print("wrote", path, len(xml), "bytes xml")
