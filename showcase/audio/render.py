"""Synthesize the instrumental and ringtone with NumPy, SciPy and FFmpeg."""

import subprocess
import wave
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np
from scipy.signal import butter, sosfilt

RATE = 48000
BEAT = 25 / 60  # 144 BPM, 25 video frames per beat
CHORDS = [
    [50, 57, 61, 64, 66],
    [49, 56, 59, 64, 68],
    [47, 54, 57, 62, 66],
    [45, 52, 59, 61, 64],
]
MELODY = [
    [4, 3, 2],
    [1, 2, 4],
    [3, 4, 2],
    [4, 2, 1],
    [1, 3, 4],
    [4, 3, 2],
    [2, 3, 1],
    [3, 2, 1],
]
OFFSETS = [[0, 0.75, 2.5], [0.5, 1.5, 2], [0, 1, 2.5], [0.5, 1.5, 3]]


def seconds(duration):
    return np.arange(round(RATE * duration)) / RATE


class Track:
    def __init__(self, bars):
        self.duration = bars * 4 * BEAT
        self.rng = np.random.default_rng(8)
        self.samples = np.zeros((round(self.duration * RATE), 2))

    def add(self, start, sound, pan=0):
        i = round(RATE * start)
        sound = sound[: len(self.samples) - i]
        self.samples[i : i + len(sound)] += sound[:, None] * np.sqrt([1 - pan, 1 + pan])

    def noise(self, t, cutoff):
        filt = butter(2, cutoff, "highpass", fs=RATE, output="sos")
        return sosfilt(filt, self.rng.normal(size=len(t)))

    def note(self, start, midi, duration, volume, pan=0, bass=False):
        t = seconds(duration)
        phase = 2 * np.pi * 440 * 2 ** ((midi - 69) / 12) * t
        depth = 0.28 if bass else 1.1
        sound = (
            np.sin(phase + depth * np.sin(phase * 2) * np.exp(-20 * t))
            + 0.18 * np.sin(phase * 2.003)
            + 0.11 * np.sin(phase * 0.998)
        )
        sound *= (
            np.minimum(t * 230, 1)
            * np.exp(-t * 4.4 / duration)
            * np.minimum((duration - t) * 75, 1)
            * volume
        )
        self.add(start, sound, pan)
        if not bass:
            for echo in (1, 2, 3):
                self.add(
                    start + 0.3125 * echo, sound * (0.23**echo), (-1) ** echo * 0.65
                )

    def drums(self, start, bar):
        t = seconds(0.25)
        kick = (
            0.278
            * np.sin(2 * np.pi * (49 * t + 2 * (1 - np.exp(-48 * t))))
            * np.exp(-18 * t)
        )
        for offset in [0, 2] if bar % 2 == 0 else [0, 1.5, 2.75]:
            self.add(start + offset * BEAT, kick)
        t = seconds(0.17)
        for offset in [1, 3]:
            self.add(
                start + offset * BEAT,
                (self.noise(t, 1600) * 0.058 + 0.053 * np.sin(1310 * t))
                * np.exp(-31 * t),
            )
        t = seconds(0.064)
        for step in range(8):
            hat = self.noise(t, 7800) * np.exp(-t * 62) * (0.026 if step % 2 else 0.009)
            self.add(start + step * 0.5 * BEAT, hat, (-1) ** step * 0.44)

    def score(self, bars):
        for bar in range(bars):
            start = 4 * bar * BEAT
            end = bar == bars - 1
            index = bar + 2 if bar in (8, 9, 20, 21, 32, 33) else bar
            chord = CHORDS[0 if end else index % 4]
            for k, midi in enumerate(chord):
                self.note(start + k * 0.029, midi, 2.4, 0.058, (k - 2) * 0.26)
            if end:
                for j, midi in enumerate([69, 76, 78, 81]):
                    self.note(start + 0.086 * j, midi, 1.8, 0.071, (j - 1.5) * 0.29)
                break
            rest = bar in (0, 13, 20, 29, bars - 2)
            if not rest:
                for offset in [0, 1.5, 3] if bar % 2 else [0, 2.5]:
                    self.note(
                        start + BEAT * offset, chord[0] - 12, 0.77, 0.19, bass=True
                    )
                for k in (2, 3, 4):
                    self.note(start + 1.5 * BEAT, chord[k], 0.43, 0.038, 0.34)
            offsets = [0, 1.5, 2.25] if 21 <= bar < 27 else OFFSETS[bar % 4]
            for j, k in enumerate(MELODY[bar % 8]):
                if bar % 8 in (2, 5) and j == 2:
                    continue
                self.note(
                    start + offsets[j] * BEAT,
                    chord[k] + 12,
                    0.94,
                    0.081,
                    (-1) ** j * 0.33,
                )
            if not rest:
                self.drums(start, bar)

    def save(self, path):
        fade = np.minimum((self.duration - seconds(self.duration)) / 1.12, 1)
        mix = np.tanh(self.samples * fade[:, None] * 1.68) * 0.9
        assert np.isfinite(mix).all() and np.max(np.abs(mix)) < 0.91
        with wave.open(str(path), "wb") as output:
            output.setparams((2, 2, RATE, 0, "NONE", ""))
            output.writeframes((mix * 32767).astype("<i2").tobytes())


if __name__ == "__main__":
    with TemporaryDirectory() as temp:
        for name, bars in [("music", 40), ("ringtone", 17)]:
            track = Track(bars)
            track.score(bars)
            source = Path(temp) / f"{name}.wav"
            track.save(source)
            subprocess.run(
                [
                    "ffmpeg",
                    "-v",
                    "error",
                    "-y",
                    "-i",
                    source,
                    "-c:a",
                    "libmp3lame",
                    "-b:a",
                    "256k",
                    f"{name}.mp3",
                ],
                check=True,
            )
