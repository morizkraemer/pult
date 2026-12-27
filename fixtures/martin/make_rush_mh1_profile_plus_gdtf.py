"""Builds Martin@Rush_MH_1_Profile_Plus.gdtf (GDTF 1.2) from the Martin user manual rev E DMX protocol."""
import os, sys, uuid, zipfile, colorsys
from xml.sax.saxutils import quoteattr as q

OUT = sys.argv[1]
FT_ID = "6F3D1B2A-4C8E-4E1B-9A57-2B5D7C1E0A11"

# ---- colours (sRGB hex -> CIE xyY) ----
def hex_to_xyY(h):
    r, g, b = (int(h[i:i + 2], 16) / 255 for i in (1, 3, 5))
    lin = lambda c: c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4
    r, g, b = lin(r), lin(g), lin(b)
    X = 0.4124 * r + 0.3576 * g + 0.1805 * b
    Y = 0.2126 * r + 0.7152 * g + 0.0722 * b
    Z = 0.0193 * r + 0.1192 * g + 0.9505 * b
    s = X + Y + Z
    if s == 0:
        return "0.312700,0.329000,0.000000"
    return f"{X/s:.6f},{Y/s:.6f},{Y*100:.6f}"

CW1 = [("Open", "#ffffff"), ("Light Blue", "#64acff"), ("Green", "#00ff00"), ("Orange", "#ffa000"),
       ("Yellow", "#ffff00"), ("Magenta", "#ff00ff"), ("Dark Blue", "#1020b0"), ("Red", "#ff0000")]
CW2 = [("Open", "#ffffff"), ("Pink", "#ff9cf8"), ("CTO 3200K", "#ffc88c"), ("Purple", "#9a30ff"),
       ("Yellow", "#ffde24"), ("Green", "#8dffa9"), ("CTO 5600K", "#fff0dc"), ("Blue", "#0000b7")]
GW1 = ["Open"] + [f"Gobo {i}" for i in range(1, 8)]
GW2 = ["Open"] + [f"Gobo {i}" for i in range(1, 9)]

# ---- channel layout: (name, geometry, attr, offset, default, functions)
# function = (name, attribute, dmx_from, extras dict, sets [(name, from, slot)])
def d(v, n=1):
    return f"{v}/{n}"

def wheel_sets(n_slots, step_list):
    # step_list: list of DMX starts for each slot (open first)
    return [(None, s, i + 1) for i, s in enumerate(step_list)]

ROT = lambda base: [  # 128-189 cw fast->slow, 190-193 stop, 194-255 ccw slow->fast
    (f"{base} CW", 128, {}), ("Stop", 190, {}), (f"{base} CCW", 194, {})]

channels = []

channels.append(dict(geo="Yoke", attr="Pan", offset="1,2", default=d(32768, 2), funcs=[
    dict(name="Pan", attr="Pan", frm=d(0, 2), phys=(-270, 270), sets=[])]))
channels.append(dict(geo="Head", attr="Tilt", offset="3,4", default=d(32768, 2), funcs=[
    dict(name="Tilt", attr="Tilt", frm=d(0, 2), phys=(-135, 135), sets=[])]))
channels.append(dict(geo="Base", attr="PositionMSpeed", offset="5", default=d(0), funcs=[
    dict(name="P/T speed fast to slow", attr="PositionMSpeed", frm=d(0), sets=[]),
    dict(name="P/T speed fast", attr="PositionMSpeed", frm=d(255), sets=[])]))
channels.append(dict(geo="Beam", attr="Dimmer", offset="6", default=d(0), funcs=[
    dict(name="Dimmer", attr="Dimmer", frm=d(0), phys=(0, 1), sets=[])]))
channels.append(dict(geo="Beam", attr="Shutter1", offset="7", default=d(8), funcs=[
    dict(name="Closed", attr="Shutter1", frm=d(0), sets=[("Closed", 0)]),
    dict(name="Open", attr="Shutter1", frm=d(8), sets=[("Open", 8)]),
    dict(name="Strobe", attr="Shutter1Strobe", frm=d(16), phys=(0.5, 20), sets=[]),
    dict(name="Open 2", attr="Shutter1", frm=d(132), sets=[("Open", 132)]),
    dict(name="Pulse open", attr="Shutter1StrobePulseOpen", frm=d(140), sets=[]),
    dict(name="Open 3", attr="Shutter1", frm=d(182), sets=[("Open", 182)]),
    dict(name="Pulse close", attr="Shutter1StrobePulseClose", frm=d(190), sets=[]),
    dict(name="Open 4", attr="Shutter1", frm=d(232), sets=[("Open", 232)]),
    dict(name="Random strobe", attr="Shutter1StrobeRandom", frm=d(240), sets=[]),
    dict(name="Open 5", attr="Shutter1", frm=d(248), sets=[("Open", 248)])]))

def color_wheel(n, offset):
    w = f"Color Wheel {n}"
    a = f"Color{n}"
    return dict(geo="Beam", attr=a, offset=offset, default=d(0), funcs=[
        dict(name="Select", attr=a, frm=d(0), wheel=w,
             sets=[(None, i * 8, i + 1) for i in range(8)]),
        dict(name="Index", attr=a, frm=d(64), wheel=w, sets=[]),
        dict(name="Spin CW", attr=f"Color{n}WheelSpin", frm=d(128), phys=(-60, -1), sets=[]),
        dict(name="Stop", attr=f"Color{n}WheelSpin", frm=d(190), phys=(0, 0), sets=[]),
        dict(name="Spin CCW", attr=f"Color{n}WheelSpin", frm=d(194), phys=(1, 60), sets=[])])

channels.append(color_wheel(1, "8"))
channels.append(color_wheel(2, "9"))

g1_shake = [64, 74, 83, 92, 101, 110, 119]
channels.append(dict(geo="Beam", attr="Gobo1", offset="10", default=d(0), funcs=[
    dict(name="Select", attr="Gobo1", frm=d(0), wheel="Gobo Wheel 1",
         sets=[(None, i * 8, i + 1) for i in range(8)]),
    dict(name="Shake", attr="Gobo1SelectShake", frm=d(64), wheel="Gobo Wheel 1",
         sets=[(f"Gobo {i + 1} shake", s, i + 2) for i, s in enumerate(g1_shake)]),
    dict(name="Spin CW", attr="Gobo1WheelSpin", frm=d(128), phys=(-60, -1), sets=[]),
    dict(name="Stop", attr="Gobo1WheelSpin", frm=d(190), phys=(0, 0), sets=[]),
    dict(name="Spin CCW", attr="Gobo1WheelSpin", frm=d(194), phys=(1, 60), sets=[])]))
channels.append(dict(geo="Beam", attr="Gobo1PosRotate", offset="11", default=d(0), funcs=[
    dict(name="Index", attr="Gobo1Pos", frm=d(0), phys=(0, 360), sets=[]),
    dict(name="Rotate CW", attr="Gobo1PosRotate", frm=d(128), phys=(-200, -1), sets=[]),
    dict(name="Stop", attr="Gobo1PosRotate", frm=d(190), phys=(0, 0), sets=[]),
    dict(name="Rotate CCW", attr="Gobo1PosRotate", frm=d(194), phys=(1, 200), sets=[])]))
g2_sel = [0, 8, 15, 22, 29, 36, 43, 50, 57]
channels.append(dict(geo="Beam", attr="Gobo2", offset="12", default=d(0), funcs=[
    dict(name="Select", attr="Gobo2", frm=d(0), wheel="Gobo Wheel 2",
         sets=[(None, s, i + 1) for i, s in enumerate(g2_sel)]),
    dict(name="Shake", attr="Gobo2SelectShake", frm=d(64), wheel="Gobo Wheel 2",
         sets=[(f"Gobo {i + 1} shake", 64 + i * 8, i + 2) for i in range(8)]),
    # manual: 128-189 CCW fast->slow, 194-255 CW slow->fast (opposite of wheel 1)
    dict(name="Spin CCW", attr="Gobo2WheelSpin", frm=d(128), phys=(60, 1), sets=[]),
    dict(name="Stop", attr="Gobo2WheelSpin", frm=d(190), phys=(0, 0), sets=[]),
    dict(name="Spin CW", attr="Gobo2WheelSpin", frm=d(194), phys=(-1, -60), sets=[])]))
channels.append(dict(geo="Beam", attr="Prism1", offset="13", default=d(0), funcs=[
    dict(name="Out", attr="Prism1", frm=d(0), sets=[("Out", 0)]),
    dict(name="3-facet", attr="Prism1", frm=d(128), wheel="Prism", sets=[(None, 128, 1)])]))
channels.append(dict(geo="Beam", attr="Prism1PosRotate", offset="14", default=d(0), funcs=[
    dict(name="Index", attr="Prism1Pos", frm=d(0), phys=(0, 360), sets=[]),
    dict(name="Rotate CW", attr="Prism1PosRotate", frm=d(128), phys=(-200, -1), sets=[]),
    dict(name="Stop", attr="Prism1PosRotate", frm=d(190), phys=(0, 0), sets=[]),
    dict(name="Rotate CCW", attr="Prism1PosRotate", frm=d(194), phys=(1, 200), sets=[])]))
channels.append(dict(geo="Beam", attr="Iris", offset="15", default=d(0), funcs=[
    dict(name="Iris", attr="Iris", frm=d(0), phys=(1, 0), sets=[])]))
channels.append(dict(geo="Beam", attr="Focus1", offset="16", default=d(0), funcs=[
    dict(name="Focus", attr="Focus1", frm=d(0), phys=(0, 1), sets=[])]))
ctl = [("No function", 0), ("Blackout on P/T move", 70), ("No blackout on P/T move", 80),
       ("Blackout on colour change", 90), ("No blackout on colour change", 100),
       ("Blackout on gobo change", 110), ("No blackout on gobo change", 120),
       ("No function", 130), ("Reset pan/tilt", 140), ("Reset colour", 150), ("Reset gobo", 160),
       ("No function", 170), ("Reset focus", 180), ("No function", 190), ("Reset all", 200),
       ("Blackout on P/T, colour, gobo", 210), ("No blackout on P/T, colour, gobo", 220),
       ("No function", 230)]
channels.append(dict(geo="Base", attr="Control1", offset="17", default=d(0), funcs=[
    dict(name="Control", attr="Control1", frm=d(0), sets=ctl)]))

# ---- attribute definitions ----
ATTRS = {  # name: (pretty, feature, activation group, physical unit)
    "Pan": ("P", "Position.PanTilt", "PanTilt", "Angle"),
    "Tilt": ("T", "Position.PanTilt", "PanTilt", "Angle"),
    "PositionMSpeed": ("Pos MSpeed", "Control.Speed", None, "Time"),
    "Dimmer": ("Dim", "Dimmer.Dimmer", None, "LuminousIntensity"),
    "Shutter1": ("Sh1", "Beam.Beam", None, None),
    "Shutter1Strobe": ("Strobe1", "Beam.Beam", None, "Frequency"),
    "Shutter1StrobePulseOpen": ("Pulse Open1", "Beam.Beam", None, "Frequency"),
    "Shutter1StrobePulseClose": ("Pulse Close1", "Beam.Beam", None, "Frequency"),
    "Shutter1StrobeRandom": ("Random1", "Beam.Beam", None, "Frequency"),
    "Color1": ("C1", "Color.Color", "ColorWheel1", None),
    "Color1WheelSpin": ("C1 Spin", "Color.Color", "ColorWheel1", "AngularSpeed"),
    "Color2": ("C2", "Color.Color", "ColorWheel2", None),
    "Color2WheelSpin": ("C2 Spin", "Color.Color", "ColorWheel2", "AngularSpeed"),
    "Gobo1": ("G1", "Gobo.Gobo", "Gobo1", None),
    "Gobo1SelectShake": ("G1 Shake", "Gobo.Gobo", "Gobo1", "Frequency"),
    "Gobo1WheelSpin": ("G1 Spin", "Gobo.Gobo", "Gobo1", "AngularSpeed"),
    "Gobo1Pos": ("G1 <>", "Gobo.Gobo", "Gobo1Pos", "Angle"),
    "Gobo1PosRotate": ("G1 <> Rot", "Gobo.Gobo", "Gobo1Pos", "AngularSpeed"),
    "Gobo2": ("G2", "Gobo.Gobo", "Gobo2", None),
    "Gobo2SelectShake": ("G2 Shake", "Gobo.Gobo", "Gobo2", "Frequency"),
    "Gobo2WheelSpin": ("G2 Spin", "Gobo.Gobo", "Gobo2", "AngularSpeed"),
    "Prism1": ("Prism1", "Beam.Beam", "Prism", None),
    "Prism1Pos": ("Prism1 <>", "Beam.Beam", "Prism", "Angle"),
    "Prism1PosRotate": ("Prism1 <> Rot", "Beam.Beam", "Prism", "AngularSpeed"),
    "Iris": ("Iris", "Beam.Beam", None, None),
    "Focus1": ("Focus1", "Focus.Focus", None, None),
    "Control1": ("Ctrl1", "Control.Control", None, None),
}
FEATURES = {"Dimmer": ["Dimmer"], "Position": ["PanTilt"], "Gobo": ["Gobo"], "Color": ["Color"],
            "Beam": ["Beam"], "Focus": ["Focus"], "Control": ["Control", "Speed"]}

x = []
w = x.append
w('<?xml version="1.0" encoding="UTF-8" standalone="no" ?>')
w('<GDTF DataVersion="1.2">')
w(f'  <FixtureType CanHaveChildren="Yes" Description={q("Martin RUSH MH 1 Profile Plus, 180 W LED spot. Built from the Martin user manual rev. E DMX protocol (17 channels, one mode). Unofficial, not from Martin.")} '
  f'FixtureTypeID="{FT_ID}" LongName="RUSH MH 1 Profile Plus" Manufacturer="Martin" Name="Rush MH 1 Profile Plus" RefFT="" ShortName="MH1 Profile+" Thumbnail="">')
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

w('    <Wheels>')
# Gobo pictures (wheels/<name>.png): wheel 1 drawn by draw_rush_mh1_gobos.py,
# wheel 2 stand-ins from QLC+'s gobo set as linked by QLC+'s Rush MH1 Profile
# (Apache 2.0); Martin publishes no gobo designs. See rush_mh1_gobos/README.md.
GOBO_DIR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "rush_mh1_gobos")
MEDIA = {}
def wheel(name, slots, media=None):
    w(f'      <Wheel Name="{name}">')
    for i, s in enumerate(slots):
        if isinstance(s, tuple):
            w(f'        <Slot Color="{hex_to_xyY(s[1])}" Name={q(s[0])}/>')
        else:
            pic = f"{media}_{i}" if media and i > 0 else None
            if pic and os.path.exists(os.path.join(GOBO_DIR, pic + ".png")):
                MEDIA[pic] = os.path.join(GOBO_DIR, pic + ".png")
                w(f'        <Slot Color="0.312700,0.329000,100.000000" MediaFileName="{pic}" Name={q(s)}/>')
            else:
                w(f'        <Slot Color="0.312700,0.329000,100.000000" Name={q(s)}/>')
    w('      </Wheel>')
wheel("Color Wheel 1", CW1)
wheel("Color Wheel 2", CW2)
wheel("Gobo Wheel 1", GW1, "gobo1")
wheel("Gobo Wheel 2", GW2, "gobo2")
w('      <Wheel Name="Prism">')
w('        <Slot Color="0.312700,0.329000,100.000000" Name="3-facet">')
for i in range(3):
    import math
    a = 2 * math.pi * i / 3
    dx, dy = 0.2 * math.cos(a), 0.2 * math.sin(a)
    w(f'          <Facet Color="0.312700,0.329000,100.000000" Rotation="{{1,0,{dx:.4f}}}{{0,1,{dy:.4f}}}{{0,0,1}}"/>')
w('        </Slot>')
w('      </Wheel>')
w('    </Wheels>')

w('    <PhysicalDescriptions>')
w('      <Emitters/><Filters/><ColorSpace Mode="sRGB"/><DMXProfiles/><CRIs/>')
w('      <Properties><OperatingTemperature High="40.000000" Low="0.000000"/><Weight Value="18.000000"/><PowerConsumption Connector="PowerIn" PowerFactor="0.870000" Value="300.000000" VoltageHigh="240.000000" VoltageLow="100.000000" FrequencyHigh="60.000000" FrequencyLow="50.000000"/></Properties>')
w('    </PhysicalDescriptions>')

# Models: rush_mh1_models/*.glb, made for Pult Vis after the manual's drawing (not from Martin)
w('    <Models>')
w('      <Model File="Base" Height="0.182000" Length="0.458000" Name="Base" PrimitiveType="Undefined" Width="0.328000"/>')
w('      <Model File="Yoke" Height="0.390000" Length="0.372000" Name="Yoke" PrimitiveType="Undefined" Width="0.190000"/>')
w('      <Model File="Head" Height="0.350000" Length="0.252000" Name="Head" PrimitiveType="Undefined" Width="0.252000"/>')
w('    </Models>')

w('    <Geometries>')
w('      <Geometry Model="Base" Name="Base" Position="{1,0,0,0}{0,1,0,0}{0,0,1,0}{0,0,0,1}">')
w('        <Axis Model="Yoke" Name="Yoke" Position="{1,0,0,0}{0,1,0,0}{0,0,1,-0.095000}{0,0,0,1}">')
w('          <Axis Model="Head" Name="Head" Position="{1,0,0,0}{0,1,0,0}{0,0,1,-0.300000}{0,0,0,1}">')
w('            <Beam BeamAngle="16.000000" BeamRadius="0.060000" BeamType="Spot" ColorRenderingIndex="70" ColorTemperature="7500.000000" FieldAngle="18.000000" LampType="LED" LuminousFlux="7100.000000" Name="Beam" PowerConsumption="180.000000" Position="{1,0,0,0}{0,1,0,0}{0,0,1,-0.180000}{0,0,0,1}" RectangleRatio="1.777700" ThrowRatio="1.000000" BeamRadius_note=""/>')
w('          </Axis>')
w('        </Axis>')
w('      </Geometry>')
w('    </Geometries>')

w('    <DMXModes>')
w('      <DMXMode Geometry="Base" Name="Standard 17ch" Description="The only DMX mode (17 channels)">')
w('        <DMXChannels>')
for ch in channels:
    cname = f'{ch["geo"]}_{ch["attr"]}'
    first = ch["funcs"][0]["name"]
    w(f'          <DMXChannel DMXBreak="1" Geometry="{ch["geo"]}" Highlight="None" InitialFunction={q(cname + "." + ch["attr"] + "." + first)} Offset="{ch["offset"]}">')
    w(f'            <LogicalChannel Attribute="{ch["attr"]}" DMXChangeTimeLimit="0.000000" Master="None" MibFade="0.000000" Snap="No">')
    for i, f in enumerate(ch["funcs"]):
        pf, pt = f.get("phys", (0, 1))
        wh = f' Wheel="{f["wheel"]}"' if f.get("wheel") else ""
        dflt = ch["default"] if i == 0 else f["frm"]
        w(f'              <ChannelFunction Attribute="{f["attr"]}" CustomName="" DMXFrom="{f["frm"]}" Default="{dflt}" Max="{pt:.6f}" Min="{pf:.6f}" Name={q(f["name"])} OriginalAttribute="" PhysicalFrom="{pf:.6f}" PhysicalTo="{pt:.6f}" RealAcceleration="0.000000" RealFade="0.000000"{wh}>')
        nbytes = 2 if "," in ch["offset"] else 1
        for s in f["sets"]:
            if len(s) == 3:
                nm, frm, slot = s
                nm_attr = f' Name={q(nm)}' if nm else ' Name=""'
                w(f'                <ChannelSet DMXFrom="{frm}/{nbytes}"{nm_attr} WheelSlotIndex="{slot}"/>')
            else:
                nm, frm = s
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
w('      <Revision Date="2026-12-09T12:00:00" ModifiedBy="Pult" Text="Built from Martin RUSH MH 1 Profile Plus user manual rev. E" UserID="0"/>')
w('      <Revision Date="2026-12-27T12:00:00" ModifiedBy="Pult" Text="Gobo pictures (stand-ins) and 3D models" UserID="0"/>')
w('      <Revision Date="2026-12-27T17:00:00" ModifiedBy="Pult" Text="Gobo wheel 1 redrawn" UserID="0"/>')
w('    </Revisions>')
w('    <FTPresets/>')
w('    <Protocols/>')
w('  </FixtureType>')
w('</GDTF>')

xml = "\n".join(x).replace(' BeamRadius_note=""', "") + "\n"
with zipfile.ZipFile(OUT, "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("description.xml", xml)
    for pic, path in sorted(MEDIA.items()):
        z.write(path, f"wheels/{pic}.png")
    for part in ("Base", "Yoke", "Head"):
        z.write(os.path.join(os.path.dirname(os.path.abspath(__file__)), "rush_mh1_models", part + ".glb"), f"models/gltf/{part}.glb")
print("wrote", OUT, len(xml), "bytes xml")
