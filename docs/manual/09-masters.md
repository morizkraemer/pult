# 9. Masters

The *Masters* window shows every master in the show: the grand master, the
rate master, speed masters in use and group masters. **+ Speed master**
assigns the next free speed master to a free executor.

## Grand master and blackout

The grand master scales all intensity output. It has a fader at the end of
the encoder bar, a strip in the *Masters* window, and can be bound to a
controller fader (Input mapping > Grand master). **B.O.** in the playback bar
(or a mapped key) is blackout. Both act on intensity only. The header shows
"Grand nn" while it is below full.

To put the grand master on an executor: executor settings, **Holds** >
Masters > Grand master.

## Group masters

`Assign Group 2 At Executor 1.109`, or Holds > Group masters: the fader scales the intensity of that
group's fixtures (and their cells), whatever plays them.

A sequence's own master at 0 takes out only its intensity (and intensity
phasers), as on MA3; its positions and colours stay.

## Speed masters 3.1 - 3.16

As on MA3 there are 16 global speed masters, **Master 3.1** to **Master 3.16**.
A speed master holds a tempo; phasers that follow it run at that tempo, and
its fader scales it (50 % = the tempo, 100 % = twice as fast).

| To | Do |
|----|----|
| Put it on a fader | `Assign Master 3.1 At Executor 1.110`, or executor settings **Holds** |
| Tap the tempo | **Learn** key on its executor, or `Learn Master 3.1` |
| Type the tempo | `Master 3.1 At BPM 120`, or the BPM field in its settings |
| Set the fader from the command line | `Master 3.1 At 50` |
| Back to normal (60 BPM, fader in the middle) | **Speed1** key on its executor, or `Speed1 Master 3.1`, `Speed1 Executor 1.110` |
| Fader back to the middle (x1), keep the tapped or Link BPM | **Fader 50 %** key on its executor (Pult addition; MA3's Speed1 drops the tap), or `Master 3.1 At 50` |
| Rate master back to 1:1 | **Rate1** key on its executor, or `Rate1` |
| Clear the tempo | **Clear BPM** in its settings |
| Follow Ableton Link | **BPM from: Ableton Link** in its settings, the **Link** tile in the Masters window, a **Link** key, or `Set Master 3.1 Property "BPMSource" "Link"` |

### Tempo from Ableton Link

DJ software and apps on the same network (Traktor, Rekordbox, Ableton Live,
CDJs through Pioneer's PRO DJ LINK Bridge, your own show control app) can share
their tempo with Ableton Link. Turn **Link on** in Menu > Network: pultd then
listens to the Link session and shows how many Link apps it sees and their
tempo. A speed master set to **Ableton Link** takes that tempo as its BPM and
follows every change; its fader still scales it as usual. With no Link app on
the network, or Link off, it keeps the last BPM.

Learn, a typed BPM, Half, Double or Speed1 switch the master back to
**Manual**. The Masters window marks masters on Link with a green **LINK** tag,
and executor displays read "128 bpm · Link".

Pult only listens: it does not show up as a Link app, does not change the
session's tempo and follows the tempo only, not the beat or bar.

### DJ decks window

To see what the DJ plays, open a **DJ decks** window (Add window > More >
Playback). It shows the Pro DJ Link players (CDJs) as **linkscope** sees them:
tempo, pitch, Play/Cue, Master, On air, Sync, the beat in the bar and the
scrolling colour waveform with beat grid and cues. linkscope is a separate app
on a computer on the DJ network; Pult finds it on its own when linkscope
announces itself, or reads the address typed in Menu > Network > linkscope
(host:port). The window only shows: the tempo still reaches speed masters over
Ableton Link.

Sizes: small = one row per player with no waveform, medium = a waveform lane
per player, large = also title, artist, time left and the whole-track
overview. The window setting **Show: Single deck** shows one deck big, with
tabs to pick it; **Auto** follows the master deck. **Waveform: Overview only**
shows just the whole-track waveform per deck, with cues and the played part
dimmed, instead of the scrolling one (lighter, it redraws a few times a second). pultd reads linkscope only
while a DJ decks window (or Menu > Network) is open, and the waveforms move
only while the window is on screen and a deck plays.

### Who follows which speed master

- **Sequence setting Speed master** (executor settings > Speed, or the sequence
  settings pop-up, `Edit Sequence n`): phasers in that sequence follow it. **None** = the
  sequence's own speed, set by a fader with the **Speed** function.
- **A phaser's own Speed master** (phaser editor): wins over the sequence
  setting.
- Programmer phasers without a link run at their own speed.

### Rate master

**Sequence setting Rate master** makes the sequence's fades, delays and waits
follow a speed master too (60 BPM with the fader at 50 % = normal time). None =
only the sequence's own **Rate** fader. A global rate master executor, where
the show has one, scales every cue fade, delay and wait (Holds > Masters >
Rate master; one executor at a time).

> **Differs from MA3:** MA3 has no Ableton Link (it takes a BPM by command, for
> example over OSC from ShowKontrol); Link is a Pult addition. Values are BPM only (no Hz or seconds entry); Speed
> Scale, Rate Scale, Speed from Rate, master names and master 16 as the sound
> master are not built. MA3's timing masters and playback masters are not
> built.
