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
| Rate master back to 1:1 | **Rate1** key on its executor, or `Rate1` |
| Clear the tempo | **Clear BPM** in its settings |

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

> **Differs from MA3:** values are BPM only (no Hz or seconds entry); Speed
> Scale, Rate Scale, Speed from Rate, master names and master 16 as the sound
> master are not built. MA3's timing masters and playback masters are not
> built.
