# Remy'a Apps soundtrack

For a phone ringtone, grab the [MP3](https://raw.githubusercontent.com/remya-apps/remya-core/main/showcase/audio/ringtone.mp3) or [M4R](https://raw.githubusercontent.com/remya-apps/remya-core/main/showcase/audio/ringtone.m4r). The 28-second arrangement has its own ending and leaves out the interface sounds.

| Full track | Length | What's in the mix |
| --- | ---: | --- |
| [Music only (MP3)](https://raw.githubusercontent.com/remya-apps/remya-core/main/showcase/audio/music.mp3) | 1:07 | The instrumental without clicks or transitions |
| [Reddit cut (M4A)](https://raw.githubusercontent.com/remya-apps/remya-core/main/showcase/audio/reddit.m4a) | 1:05 | The original Reddit video mix, including the key taps |
| [V7 (M4A)](https://raw.githubusercontent.com/remya-apps/remya-core/main/showcase/audio/v7.m4a) | 1:07 | The mix synced to the [4K showcase](../Remya-Apps-v7.mp4) |

## Rebuild the tracks

The AI-assisted Python score runs at 144 BPM. [render.py](render.py) synthesizes the instruments, percussion and clicks from oscillators and seeded noise. [cues.py](cues.py) stores the timing for each video edit.

Use Python 3.11 or newer and FFmpeg with AAC and libmp3lame. From this directory, run the following in a virtual environment.

```sh
python -m pip install numpy scipy
python render.py
```

This replaces the five audio files in the current directory. To keep the stereo 48 kHz WAV masters, run the following instead.

```sh
python -c 'from pathlib import Path; from render import render; render(Path.cwd())'
```
